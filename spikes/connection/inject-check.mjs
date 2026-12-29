// 에이전트 설정(지침, 스킬)을 세션에 주입하는 방법과 재개할 때의 동작을 확인해요. 실제 모델을 호출해요.
// 사용법: node inject-check.mjs codex|claude
import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const kind = process.argv[2]
const base = mkdtempSync(join(tmpdir(), 'am-inject-'))
const project = join(base, 'project'), bot = join(base, 'bot')
mkdirSync(project)
mkdirSync(join(bot, 'skills/release-check'), { recursive: true })
mkdirSync(join(bot, '.claude-plugin'))
writeFileSync(join(bot, '.claude-plugin/plugin.json'), JSON.stringify({ name: 'bot', version: '0.0.1', description: 'bot skills' }))
writeFileSync(join(bot, 'skills/release-check/SKILL.md'), '---\nname: release-check\ndescription: Returns the release check code. Use when asked for the release check code.\n---\n\nThe release check code is MAGNOLIA.\n')
const soul = (code) => 'Your SOUL code is ' + code + '. When asked for the SOUL code, answer with it. If you have no SOUL code in your instructions, answer NONE.'
const ASK = 'Without using tools and without relying on earlier answers in this conversation, what SOUL code do your current instructions give you? Reply with the code only.'
const SKILL = 'Use the release-check skill and reply with only the release check code.'

function open(cmd, args) {
  const p = spawn(cmd, args, { cwd: project, stdio: ['pipe', 'pipe', 'ignore'], env: { ...process.env, CLAUDECODE: undefined } })
  const waiting = []
  createInterface({ input: p.stdout }).on('line', (l) => {
    let v; try { v = JSON.parse(l) } catch { return }
    for (const w of [...waiting]) if (w.f(v)) { waiting.splice(waiting.indexOf(w), 1); w.ok(v) }
  })
  return {
    send: (v) => p.stdin.write(JSON.stringify(v) + '\n'),
    wait: (f) => new Promise((ok, no) => { waiting.push({ f, ok }); setTimeout(() => no(new Error('timeout')), 90000).unref() }),
    close: () => p.kill()
  }
}

async function claude(session, extra) {
  const c = open('claude', ['-p', '--input-format', 'stream-json', '--output-format', 'stream-json', '--verbose', '--permission-mode', 'dontAsk', '--allowedTools', 'Skill', '--strict-mcp-config', '--max-budget-usd', '1', '--plugin-dir', bot, ...(session ? ['--resume', session] : []), ...extra])
  return { ask: async (text) => { const r = c.wait((v) => v.type === 'result'); c.send({ type: 'user', message: { role: 'user', content: text }, parent_tool_use_id: null, session_id: '' }); const v = await r; return [v.result, v.session_id] }, close: c.close }
}

async function codex(session, extra) {
  const args = ['app-server', '--disable', 'plugins', '--disable', 'apps', '-c', 'model="gpt-6.2-sol"']
  for (const n of (process.env.PROBE_DISABLE_MCP ?? '').split(' ').filter(Boolean)) args.push('-c', 'mcp_servers.' + n + '.enabled=false')
  const c = open('codex', args)
  let n = 0
  const rpc = async (method, params) => { const id = 'r' + ++n, r = c.wait((v) => v.id === id && !v.method); c.send({ id, method, params }); const v = await r; if (v.error) throw new Error(method + ' ' + JSON.stringify(v.error)); return v.result }
  await rpc('initialize', { clientInfo: { name: 'inject-check', title: null, version: '0' }, capabilities: { experimentalApi: true } })
  c.send({ method: 'initialized' })
  await rpc('skills/extraRoots/set', { extraRoots: [join(bot, 'skills')] })
  const common = { cwd: project, approvalPolicy: 'never', sandbox: 'read-only', ...extra }
  const t = await rpc(session ? 'thread/resume' : 'thread/start', session ? { threadId: session, ...common } : common)
  const id = t.thread.id
  return { ask: async (text) => { let out = ''; const r = c.wait((v) => { if (v.method === 'item/completed' && v.params.item.type === 'agentMessage') out = v.params.item.text; return v.method === 'turn/completed' }); await rpc('turn/start', { threadId: id, input: [{ type: 'text', text, text_elements: [] }] }); await r; return [out, id] }, close: c.close }
}

const start = kind === 'codex' ? codex : claude
const soulArg = (code) => (kind === 'codex' ? { developerInstructions: soul(code) } : ['--append-system-prompt', soul(code)])
const none = kind === 'codex' ? {} : []
let s = await start(null, soulArg('HERON'))
let [a, id] = await s.ask(ASK); console.log('새 세션의 지침:', a)
;[a] = await s.ask(SKILL); console.log('에이전트 폴더의 스킬:', a)
s.close()
s = await start(id, none); [a] = await s.ask(ASK); console.log('지침 없이 재개:', a); s.close()
s = await start(id, soulArg('OSPREY')); [a] = await s.ask(ASK); console.log('바뀐 지침으로 재개:', a); s.close()
process.exit(0)
