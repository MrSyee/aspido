//! 실제 Codex와 Claude Code로 연결 구조를 검증해요.
//! 사용법: probe codex | probe claude | probe load
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    os::unix::{net::UnixStream, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Res<T> = Result<T, String>;
const TURN: Duration = Duration::from_secs(180);
static NEXT: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
fn unique() -> String {
    format!(
        "{}-{}-{}",
        now_ms(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// session-host에 접속한 화면 하나예요.
struct Client {
    out: UnixStream,
    input: BufReader<UnixStream>,
    buf: String,
    seq: u64,
    gaps: u64,
}
impl Client {
    fn connect(socket: &Path, after: u64) -> Res<Self> {
        let end = Instant::now() + Duration::from_secs(10);
        let mut out = loop {
            match UnixStream::connect(socket) {
                Ok(s) => break s,
                Err(e) if Instant::now() > end => return Err(format!("connect: {e}")),
                Err(_) => thread::sleep(Duration::from_millis(30)),
            }
        };
        writeln!(out, "{}", json!({"after": after})).map_err(|e| e.to_string())?;
        out.set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let input = BufReader::new(out.try_clone().unwrap());
        Ok(Self {
            out,
            input,
            buf: String::new(),
            seq: after,
            gaps: 0,
        })
    }
    fn send_as(&mut self, id: &str, data: Value) -> Res<()> {
        writeln!(self.out, "{}", json!({"id": id, "data": data})).map_err(|e| e.to_string())
    }
    fn send(&mut self, data: Value) -> Res<()> {
        self.send_as(&unique(), data)
    }
    fn next(&mut self, end: Instant) -> Res<Value> {
        loop {
            match self.input.read_line(&mut self.buf) {
                Ok(0) => return Err("host closed".into()),
                Ok(_) if self.buf.ends_with('\n') => {
                    let v: Value = serde_json::from_str(&self.buf).map_err(|e| e.to_string())?;
                    self.buf.clear();
                    let seq = v["seq"].as_u64().unwrap();
                    if seq != self.seq + 1 {
                        self.gaps += 1;
                    }
                    self.seq = seq;
                    return Ok(v);
                }
                _ if Instant::now() > end => return Err("timeout".into()),
                _ => {}
            }
        }
    }
    fn wait(
        &mut self,
        what: &str,
        limit: Duration,
        mut f: impl FnMut(&Value) -> bool,
    ) -> Res<Value> {
        let end = Instant::now() + limit;
        loop {
            let v = self.next(end).map_err(|e| format!("{what}: {e}"))?;
            if v["dir"] == "exit" {
                return Err(format!("{what}: CLI exited {}", v["data"]));
            }
            if v["dir"] == "out" && f(&v["data"]) {
                return Ok(v["data"].clone());
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Codex,
    Claude,
}
#[derive(Debug)]
enum Ask {
    Tool,
    Question,
}

/// 도구별 메시지 차이를 감추는 가장 작은 어댑터예요.
struct Session {
    kind: Kind,
    dir: PathBuf,
    socket: PathBuf,
    host: Child,
    c: Client,
    id: String,
    turn: String,
}

const SOUL: &str = "Your SOUL code is HERON. When asked for the SOUL code, answer with it. When asked to run a shell command, run exactly that command once with your shell tool in the foreground, and never retry if it is declined.";

impl Session {
    fn start(kind: Kind, dir: &Path, resume: Option<&str>) -> Res<Self> {
        let name = unique();
        // macOS의 socket 경로 길이 제한(104바이트) 때문에 짧은 경로를 써요.
        let socket = PathBuf::from(format!("/tmp/am-{name}.sock"));
        let mut args: Vec<String> = match kind {
            Kind::Codex => codex_args(),
            Kind::Claude => [
                "claude",
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--permission-prompt-tool",
                "stdio",
                "--permission-mode",
                "default",
                "--max-budget-usd",
                "2",
                "--settings",
                // 사용자 설정이 Bash 전체를 허용해도 ask 규칙이 우선해서 승인 요청이 앱으로 와요.
                r#"{"permissions":{"ask":["Bash"]}}"#,
                "--append-system-prompt",
                SOUL,
            ]
            .map(String::from)
            .to_vec(),
        };
        if let (Kind::Claude, Some(id)) = (kind, resume) {
            args.extend(["--resume".into(), id.into()]);
        }
        let host = Command::new(env::current_exe().unwrap().with_file_name("session-host"))
            .arg(&socket)
            .arg(dir.join(format!("../{name}.jsonl")))
            .arg(dir)
            .args(args)
            // 다른 앱 안에서 검증을 실행해도 중첩 세션으로 취급되지 않게 해요.
            .env_remove("CLAUDECODE")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(dir.join(format!("../{name}.err"))).unwrap())
            .process_group(0)
            .spawn()
            .map_err(|e| e.to_string())?;
        let c = Client::connect(&socket, 0)?;
        let mut s = Self {
            kind,
            dir: dir.into(),
            socket,
            host,
            c,
            id: String::new(),
            turn: String::new(),
        };
        match kind {
            Kind::Codex => {
                s.rpc("initialize", json!({"clientInfo": {"name": "agent-manager-probe", "title": null, "version": "0"}, "capabilities": {"experimentalApi": true}}))?;
                s.c.send(json!({"method": "initialized"}))?;
                let common = json!({"cwd": dir, "approvalPolicy": "untrusted", "sandbox": "workspace-write", "developerInstructions": SOUL});
                let r = match resume {
                    Some(id) => {
                        let mut p = common;
                        p["threadId"] = json!(id);
                        s.rpc("thread/resume", p)?
                    }
                    None => s.rpc("thread/start", common)?,
                };
                s.id = r["thread"]["id"].as_str().ok_or("no thread id")?.into();
            }
            Kind::Claude => {
                s.control(json!({"subtype": "initialize", "hooks": null}))?;
            }
        }
        Ok(s)
    }
    fn rpc(&mut self, method: &str, params: Value) -> Res<Value> {
        let id = unique();
        self.c
            .send(json!({"id": id, "method": method, "params": params}))?;
        let r = self.c.wait(method, Duration::from_secs(60), |v| {
            v["id"] == id.as_str() && v.get("method").is_none()
        })?;
        match r.get("error") {
            Some(e) => Err(format!("{method}: {e}")),
            None => Ok(r["result"].clone()),
        }
    }
    fn control(&mut self, request: Value) -> Res<Value> {
        let id = unique();
        self.c
            .send(json!({"type": "control_request", "request_id": id, "request": request}))?;
        let r = self.c.wait("control", Duration::from_secs(60), |v| {
            v["type"] == "control_response" && v["response"]["request_id"] == id.as_str()
        })?;
        if r["response"]["subtype"] == "success" {
            Ok(r["response"]["response"].clone())
        } else {
            Err(r.to_string())
        }
    }
    fn prompt(&mut self, text: &str) -> Res<()> {
        match self.kind {
            Kind::Codex => {
                let r = self.rpc("turn/start", json!({"threadId": self.id, "input": [{"type": "text", "text": text, "text_elements": []}]}))?;
                self.turn = r["turn"]["id"].as_str().ok_or("no turn id")?.into();
                Ok(())
            }
            Kind::Claude => self.c.send(claude_user(text)),
        }
    }
    fn steer(&mut self, text: &str) -> Res<()> {
        match self.kind {
            Kind::Codex => self.rpc("turn/steer", json!({"threadId": self.id, "expectedTurnId": self.turn, "input": [{"type": "text", "text": text, "text_elements": []}]})).map(drop),
            Kind::Claude => self.c.send(claude_user(text)),
        }
    }
    fn interrupt(&mut self) -> Res<()> {
        match self.kind {
            Kind::Codex => self
                .rpc(
                    "turn/interrupt",
                    json!({"threadId": self.id, "turnId": self.turn}),
                )
                .map(drop),
            Kind::Claude => self.control(json!({"subtype": "interrupt"})).map(drop),
        }
    }
    /// Codex는 턴을 중단해도 이미 시작한 명령을 계속 실행하므로 따로 정리해야 해요.
    fn stop_commands(&mut self) -> Res<()> {
        match self.kind {
            Kind::Codex => self
                .rpc(
                    "thread/backgroundTerminals/clean",
                    json!({"threadId": self.id}),
                )
                .map(drop),
            Kind::Claude => Ok(()),
        }
    }
    fn wait_ask(&mut self) -> Res<(Ask, Value)> {
        let kind = self.kind;
        let v = self.c.wait("request", TURN, |v| is_ask(kind, v))?;
        let q = v["method"] == "item/tool/requestUserInput"
            || v["request"]["tool_name"] == "AskUserQuestion";
        Ok((if q { Ask::Question } else { Ask::Tool }, v))
    }
    fn answer(&mut self, ask: &Value, allow: bool) -> Res<()> {
        let data = match self.kind {
            Kind::Codex => {
                json!({"id": ask["id"], "result": {"decision": if allow { "accept" } else { "decline" }}})
            }
            Kind::Claude => {
                let r = if allow {
                    json!({"behavior": "allow", "updatedInput": ask["request"]["input"]})
                } else {
                    json!({"behavior": "deny", "message": "The user declined. Do not retry."})
                };
                claude_reply(ask, r)
            }
        };
        self.c.send(data)
    }
    fn answer_question(&mut self, ask: &Value, label: &str) -> Res<()> {
        let data = match self.kind {
            Kind::Codex => {
                let q = &ask["params"]["questions"][0];
                json!({"id": ask["id"], "result": {"answers": {q["id"].as_str().ok_or("question id")?: {"answers": [label]}}}})
            }
            Kind::Claude => {
                let mut input = ask["request"]["input"].clone();
                let q = input["questions"][0]["question"]
                    .as_str()
                    .ok_or("question text")?
                    .to_string();
                input["answers"] = json!({q: label});
                claude_reply(ask, json!({"behavior": "allow", "updatedInput": input}))
            }
        };
        self.c.send(data)
    }
    /// 턴이 끝날 때까지 기다리고 (상태, 에이전트가 쓴 글)을 돌려줘요.
    fn finish(&mut self) -> Res<(String, String)> {
        let (kind, mut text, mut id) = (self.kind, String::new(), String::new());
        let end = self.c.wait("turn end", TURN, |v| match kind {
            Kind::Codex => {
                if v["method"] == "item/completed" && v["params"]["item"]["type"] == "agentMessage"
                {
                    text += v["params"]["item"]["text"].as_str().unwrap_or("");
                }
                v["method"] == "turn/completed"
            }
            Kind::Claude => {
                if let Some(s) = v["session_id"].as_str() {
                    id = s.into();
                }
                if v["type"] == "assistant" {
                    for b in v["message"]["content"].as_array().into_iter().flatten() {
                        text += b["text"].as_str().unwrap_or("");
                    }
                }
                v["type"] == "result"
            }
        })?;
        if !id.is_empty() {
            self.id = id;
        }
        let status = match kind {
            Kind::Codex => end["params"]["turn"]["status"]
                .as_str()
                .unwrap_or("?")
                .to_string(),
            Kind::Claude => end["subtype"].as_str().unwrap_or("?").to_string(),
        };
        Ok((status, text))
    }
    fn exists(&self, f: &str) -> bool {
        self.dir.join(f).exists()
    }
    fn stop(&mut self) {
        let _ = self.host.kill();
        let _ = self.host.wait();
        let _ = fs::remove_file(&self.socket);
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}
fn claude_user(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}, "parent_tool_use_id": null, "session_id": ""})
}
fn claude_reply(ask: &Value, r: Value) -> Value {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": ask["request_id"], "response": r}})
}
fn is_ask(kind: Kind, v: &Value) -> bool {
    match kind {
        Kind::Codex => {
            v.get("id").is_some()
                && v["method"].as_str().is_some_and(|m| {
                    m.ends_with("requestApproval") || m.ends_with("requestUserInput")
                })
        }
        Kind::Claude => v["type"] == "control_request" && v["request"]["subtype"] == "can_use_tool",
    }
}
fn alive(pid: u64) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

struct Report(u32);
/// MCP 도구는 셸 승인을 거치지 않고 명령을 실행할 수 있어서, 허용하지 않은 서버와 플러그인을 꺼요.
fn codex_args() -> Vec<String> {
    let mut a: Vec<String> = [
        "codex",
        "app-server",
        "--enable",
        "default_mode_request_user_input",
        "--disable",
        "plugins",
        "--disable",
        "apps",
    ]
    .map(String::from)
    .to_vec();
    if let Ok(model) = env::var("PROBE_CODEX_MODEL") {
        a.extend(["-c".into(), format!("model={model:?}")]);
    }
    if let Ok(path) = env::var("PROBE_CODEX_CATALOG") {
        a.extend(["-c".into(), format!("model_catalog_json={path:?}")]);
    }
    for name in env::var("PROBE_DISABLE_MCP")
        .unwrap_or_default()
        .split_whitespace()
    {
        a.extend(["-c".into(), format!("mcp_servers.{name}.enabled=false")]);
    }
    a
}
impl Report {
    fn check(&mut self, name: &str, r: Res<String>) {
        match r {
            Ok(d) => println!("PASS  {name}  {d}"),
            Err(e) => {
                self.0 += 1;
                println!("FAIL  {name}  {}", e.chars().take(500).collect::<String>());
            }
        }
    }
}
fn ensure(ok: bool, detail: impl Into<String>) -> Res<String> {
    let d: String = detail.into().replace('\n', " ").chars().take(160).collect();
    if ok {
        Ok(d)
    } else {
        Err(d)
    }
}

fn run(kind: Kind) -> Res<u32> {
    let base = env::temp_dir().join(format!("agent-manager-probe-{}", unique()));
    let dir = base.join("project");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let rule = "The PROJECT code is WALNUT. When asked for the PROJECT code, answer with it.\n";
    fs::write(dir.join("AGENTS.md"), rule).unwrap();
    fs::write(dir.join("CLAUDE.md"), rule).unwrap();
    println!("logs: {}", base.display());
    let mut rep = Report(0);
    let t = Instant::now();
    let mut s = Session::start(kind, &dir, None)?;
    rep.check("1 시작", Ok(format!("{}ms", t.elapsed().as_millis())));

    let r = (|| {
        s.prompt("Without using tools, reply with the PROJECT code and the SOUL code. Also remember the word CEDAR for later.")?;
        let (st, text) = s.finish()?;
        ensure(
            text.contains("WALNUT") && text.contains("HERON"),
            format!("{st}: {text}"),
        )
    })();
    rep.check("2 프로젝트 규칙과 SOUL 결합", r);

    let r = (|| {
        s.prompt("Run this shell command: touch approved.txt")?;
        let (_, ask) = s.wait_ask()?;
        let before = s.exists("approved.txt");
        s.answer(&ask, true)?;
        let (st, _) = s.finish()?;
        ensure(
            !before && s.exists("approved.txt"),
            format!("{st}, 승인 전 파일 없음={}", !before),
        )
    })();
    rep.check("3 승인", r);

    let r = (|| {
        s.prompt("Run this shell command: touch denied.txt")?;
        let (_, ask) = s.wait_ask()?;
        s.answer(&ask, false)?;
        let (st, _) = s.finish()?;
        ensure(
            !s.exists("denied.txt"),
            format!("{st}, 거절한 명령 실행 안 됨"),
        )
    })();
    rep.check("4 거절", r);

    let r = (|| {
        let tool = if kind == Kind::Codex {
            "request_user_input"
        } else {
            "AskUserQuestion"
        };
        s.prompt(&format!("Use the {tool} tool to ask me one question: which color, with options Red and Blue. Then reply with only the color I chose."))?;
        let (k, ask) = s.wait_ask()?;
        if !matches!(k, Ask::Question) {
            return Err(format!("질문이 아닌 요청: {ask}"));
        }
        s.answer_question(&ask, "Blue")?;
        let (st, text) = s.finish()?;
        ensure(text.contains("Blue"), format!("{st}: {text}"))
    })();
    rep.check("5 질문과 답변", r);

    let r = (|| {
        s.prompt("Run this shell command: sleep 6 && touch steered.txt . Afterwards reply DONE.")?;
        let (_, ask) = s.wait_ask()?;
        s.answer(&ask, true)?;
        thread::sleep(Duration::from_secs(1));
        s.steer("Additional instruction: include the word PINEAPPLE in your final reply.")?;
        let still_running = !s.exists("steered.txt");
        let (st, mut text) = s.finish()?;
        // Claude는 추가 지시를 같은 턴에 합치거나 다음 턴으로 이어서 처리할 수 있어요.
        let same = text.contains("PINEAPPLE");
        if !same && kind == Kind::Claude {
            text = s.finish()?.1;
        }
        ensure(
            still_running && s.exists("steered.txt") && text.contains("PINEAPPLE"),
            format!("{st}, 같은 턴={same}: {text}"),
        )
    })();
    rep.check("6 진행 중 추가 지시", r);

    // 화면 역할의 별도 프로세스가 지시를 보낸 뒤, 승인 요청을 받은 상태에서 SIGKILL로 종료돼요.
    let r = (|| {
        let mark = base.join("viewer.json");
        let mut viewer = Command::new(env::current_exe().unwrap())
            .args([
                "viewer",
                if kind == Kind::Codex {
                    "codex"
                } else {
                    "claude"
                },
            ])
            .arg(&s.socket)
            .arg(s.c.seq.to_string())
            .arg(&s.id)
            .arg(&mark)
            .spawn()
            .map_err(|e| e.to_string())?;
        let end = Instant::now() + TURN;
        while !mark.exists() && Instant::now() < end {
            thread::sleep(Duration::from_millis(50));
        }
        viewer.kill().map_err(|e| e.to_string())?;
        viewer.wait().ok();
        let seen: Value =
            serde_json::from_str(&fs::read_to_string(&mark).map_err(|_| "viewer saw no request")?)
                .map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_secs(1));
        // 새 화면: 처음부터 재생해서 답하지 않은 요청을 찾아 답해요.
        s.c = Client::connect(&s.socket, s.c.seq)?;
        let (_, ask) = s.wait_ask()?;
        s.answer(&ask, true)?;
        thread::sleep(Duration::from_millis(500));
        // 명령이 도는 동안 다시 끊고, 받은 순번 이후만 이어서 받아요.
        let after = s.c.seq;
        s.c = Client::connect(&s.socket, after)?;
        thread::sleep(Duration::from_secs(5));
        let (st, _) = s.finish()?;
        ensure(
            s.exists("survived.txt") && s.c.gaps == 0,
            format!(
                "{st}, 종료 시점 순번 {}, 재접속 뒤 누락·중복 {}",
                seen["seq"], s.c.gaps
            ),
        )
    })();
    rep.check("7 화면 강제 종료 뒤 재접속", r);

    let r = (|| {
        s.prompt("Run this shell command: sleep 20 && touch interrupted.txt")?;
        let (_, ask) = s.wait_ask()?;
        s.answer(&ask, true)?;
        thread::sleep(Duration::from_secs(2));
        let t = Instant::now();
        s.interrupt()?;
        let (st, _) = s.finish()?;
        let ms = t.elapsed().as_millis();
        s.stop_commands()?;
        thread::sleep(Duration::from_secs(20));
        ensure(
            !s.exists("interrupted.txt"),
            format!(
                "{st}, {ms}ms, 중단한 명령이 끝까지 실행됨={}",
                s.exists("interrupted.txt")
            ),
        )
    })();
    rep.check("8 중단", r);

    let r = (|| {
        let first: Value = serde_json::from_str(&{
            let mut c = Client::connect(&s.socket, 0)?;
            c.next(Instant::now() + Duration::from_secs(5))?.to_string()
        })
        .unwrap();
        let pid = first["data"]["pid"].as_u64().ok_or("no pid")?;
        s.stop();
        let end = Instant::now() + Duration::from_secs(10);
        while alive(pid) && Instant::now() < end {
            thread::sleep(Duration::from_millis(100));
        }
        ensure(!alive(pid), format!("CLI pid {pid}"))
    })();
    rep.check("9 session-host 강제 종료 시 CLI도 종료", r);

    let id = s.id.clone();
    let r = (|| {
        let mut s2 = Session::start(kind, &dir, Some(&id))?;
        s2.prompt(
            "Without using tools, reply with the word I asked you to remember, and the SOUL code.",
        )?;
        let (st, text) = s2.finish()?;
        let ok = text.contains("CEDAR") && text.contains("HERON") && s2.id == id;
        let d = format!("{st}, 세션 id 유지={}: {text}", s2.id == id);
        if kind == Kind::Codex {
            let _ = s2.rpc("thread/archive", json!({"threadId": id}));
        }
        ensure(ok, d)
    })();
    rep.check("10 새 프로세스에서 재개", r);
    println!("session: {id}");
    Ok(rep.0)
}

/// 강제 종료될 화면이에요. 승인 요청을 보면 표시 파일을 남기고 답하지 않은 채 멈춰 있어요.
fn viewer(a: &[String]) -> Res<()> {
    let kind = if a[0] == "codex" {
        Kind::Codex
    } else {
        Kind::Claude
    };
    let mut c = Client::connect(Path::new(&a[1]), a[2].parse().unwrap())?;
    let text = "Run this shell command: sleep 4 && touch survived.txt";
    c.send(match kind {
        Kind::Codex => json!({"id": unique(), "method": "turn/start", "params": {"threadId": a[3], "input": [{"type": "text", "text": text, "text_elements": []}]}}),
        Kind::Claude => claude_user(text),
    })?;
    c.wait("viewer", TURN, |v| is_ask(kind, v))?;
    fs::write(&a[4], json!({"seq": c.seq}).to_string()).unwrap();
    thread::sleep(Duration::from_secs(600));
    Ok(())
}

/// 세션 10개가 초당 100개씩 이벤트를 낼 때의 전달 지연과, 같은 id의 중복 전송을 확인해요.
fn load() -> Res<u32> {
    let base = env::temp_dir().join(format!("agent-manager-load-{}", unique()));
    fs::create_dir_all(&base).unwrap();
    let me = env::current_exe().unwrap();
    let mut hosts = vec![];
    let mut readers = vec![];
    for i in 0..10 {
        let socket = PathBuf::from(format!("/tmp/am-load-{}-{i}.sock", std::process::id()));
        hosts.push(
            Command::new(me.with_file_name("session-host"))
                .arg(&socket)
                .arg(base.join(format!("{i}.jsonl")))
                .arg(&base)
                .arg(&me)
                .arg("emit")
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        );
        readers.push(thread::spawn(move || -> Res<(Vec<u64>, u64)> {
            let mut c = Client::connect(&socket, 0)?;
            let (mut lat, end) = (vec![], Instant::now() + Duration::from_secs(40));
            loop {
                let v = c.next(end)?;
                if v["dir"] == "exit" {
                    return Ok((lat, c.gaps));
                }
                if let Some(t) = v["data"]["t"].as_u64() {
                    lat.push(now_ms().saturating_sub(t));
                }
            }
        }));
    }
    let (mut all, mut gaps) = (vec![], 0);
    for r in readers {
        let (l, g) = r.join().unwrap()?;
        all.extend(l);
        gaps += g;
    }
    for mut h in hosts {
        h.wait().ok();
    }
    all.sort();
    let mut rep = Report(0);
    let max = *all.last().unwrap();
    rep.check(
        "부하: 세션 10개",
        ensure(
            all.len() == 10_000 && gaps == 0 && max < 2000,
            format!(
                "이벤트 {}, 누락·중복 {gaps}, p50 {}ms, p99 {}ms, 최대 {max}ms",
                all.len(),
                all[all.len() / 2],
                all[all.len() * 99 / 100]
            ),
        ),
    );

    let socket = PathBuf::from(format!("/tmp/am-dup-{}.sock", std::process::id()));
    let mut h = Command::new(me.with_file_name("session-host"))
        .arg(&socket)
        .arg(base.join("dup.jsonl"))
        .arg(&base)
        .arg("cat")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let r = (|| {
        for _ in 0..2 {
            Client::connect(&socket, 0)?.send_as("same", json!({"n": 1}))?;
            thread::sleep(Duration::from_millis(200));
        }
        let mut c = Client::connect(&socket, 0)?;
        let mut n = 0;
        while let Ok(v) = c.next(Instant::now() + Duration::from_millis(500)) {
            n += (v["dir"] == "out") as u32;
        }
        ensure(n == 1, format!("두 번 보낸 지시가 {n}번 전달됨"))
    })();
    h.kill().ok();
    h.wait().ok();
    let _ = fs::remove_file(&socket);
    rep.check("중복 전송 방지", r);
    Ok(rep.0)
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("codex") => run(Kind::Codex),
        Some("claude") => run(Kind::Claude),
        Some("load") => load(),
        Some("viewer") => viewer(&a[1..]).map(|_| 0),
        Some("emit") => {
            for n in 0..1000 {
                println!("{}", json!({"n": n, "t": now_ms()}));
                thread::sleep(Duration::from_millis(10));
            }
            Ok(0)
        }
        _ => Err("usage: probe codex|claude|load".into()),
    };
    match r {
        Ok(0) => {}
        Ok(n) => {
            eprintln!("{n} failed");
            std::process::exit(1)
        }
        Err(e) => {
            eprintln!("ERROR {e}");
            std::process::exit(1)
        }
    }
}
