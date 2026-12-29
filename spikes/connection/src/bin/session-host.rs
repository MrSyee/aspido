//! CLI 프로세스 하나의 입출력을 소유하고, 모든 줄을 순번과 함께 파일에 남긴 뒤 접속자에게 전달해요.
//! 사용법: session-host <socket> <log> <cwd> <command> [args...]
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    env, fs,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener, net::UnixStream},
    process::{ChildStdin, Command, Stdio},
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct State {
    seq: u64,
    log: fs::File,
    log_path: String,
    clients: Vec<Sender<String>>,
    sent_ids: HashSet<String>,
}

impl State {
    /// 파일에 먼저 쓰고 나서 전달해요. 전달 도중 접속이 끊겨도 파일에서 복구할 수 있어요.
    fn record(&mut self, mut entry: Value) {
        self.seq += 1;
        entry["seq"] = json!(self.seq);
        entry["at"] = json!(now_ms());
        let line = format!("{entry}\n");
        self.log.write_all(line.as_bytes()).expect("write log");
        self.clients.retain(|c| c.send(line.clone()).is_ok());
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn serve(
    stream: UnixStream,
    state: Arc<Mutex<State>>,
    stdin: Arc<Mutex<ChildStdin>>,
) -> Option<()> {
    let mut lines = BufReader::new(stream.try_clone().ok()?).lines();
    let hello: Value = serde_json::from_str(&lines.next()?.ok()?).ok()?;
    let after = hello["after"].as_u64()?;
    let (tx, rx) = channel::<String>();
    {
        // 재생과 구독 등록을 같은 잠금 안에서 처리해야 그 사이의 이벤트가 빠지지 않아요.
        let mut s = state.lock().unwrap();
        for line in fs::read_to_string(&s.log_path).ok()?.lines() {
            let v: Value = serde_json::from_str(line).ok()?;
            if v["seq"].as_u64()? > after {
                tx.send(format!("{line}\n")).ok()?;
            }
        }
        s.clients.push(tx);
    }
    let mut out = stream;
    thread::spawn(move || {
        for line in rx {
            if out.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
    });
    for line in lines {
        let msg: Value = serde_json::from_str(&line.ok()?).ok()?;
        let id = msg["id"].as_str()?.to_string();
        // 같은 id는 한 번만 CLI에 전달해요. 재접속한 화면이 다시 보내도 지시가 중복되지 않아요.
        let mut s = state.lock().unwrap();
        if s.sent_ids.insert(id.clone()) {
            s.record(json!({"dir": "in", "id": id, "data": msg["data"]}));
            drop(s);
            let mut input = stdin.lock().unwrap();
            writeln!(input, "{}", msg["data"]).ok()?;
            input.flush().ok()?;
        }
    }
    Some(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let (socket, log_path, cwd) = (&args[1], &args[2], &args[3]);
    let mut child = Command::new(&args[4])
        .args(&args[5..])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn CLI");
    let state = Arc::new(Mutex::new(State {
        seq: 0,
        log: fs::OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(log_path)
            .expect("create log"),
        log_path: log_path.clone(),
        clients: vec![],
        sent_ids: HashSet::new(),
    }));
    fs::set_permissions(log_path, fs::Permissions::from_mode(0o600)).unwrap();
    state
        .lock()
        .unwrap()
        .record(json!({"dir": "host", "data": {"pid": child.id()}}));
    let stdin = Arc::new(Mutex::new(child.stdin.take().unwrap()));
    let listener = UnixListener::bind(socket).expect("bind socket");
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600)).unwrap();
    {
        let state = state.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (state, stdin) = (state.clone(), stdin.clone());
                thread::spawn(move || serve(stream, state, stdin));
            }
        });
    }
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let Ok(line) = line else { break };
        let data = serde_json::from_str(&line).unwrap_or(Value::String(line));
        state
            .lock()
            .unwrap()
            .record(json!({"dir": "out", "data": data}));
    }
    let code = child.wait().ok().and_then(|s| s.code());
    state
        .lock()
        .unwrap()
        .record(json!({"dir": "exit", "data": {"code": code}}));
    thread::sleep(Duration::from_millis(300));
    let _ = fs::remove_file(socket);
}
