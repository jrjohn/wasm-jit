// Drive headless Chrome over raw CDP (node>=22 global WebSocket; no deps):
// load browser_harness.html, run the .wasm, write the canvas RGBA + frame times.
//   node run_browser.mjs <seed.wasm> <w> <h> <t> <jitter> <benchFrames> <out.rgba> <out.times.json>
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const [wasm, w, h, t, j, n, outRgba, outTimes] = process.argv.slice(2);
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 9300 + Math.floor(Math.random() * 500);
const prof = mkdtempSync(join(tmpdir(), 'seedcdp-'));
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${prof}`,
  '--force-device-scale-factor=1', '--no-first-run', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let ws;
for (let i = 0; i < 100; i++) {
  try { const l = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const p = l.find(x => x.type === 'page'); if (p) { ws = new WebSocket(p.webSocketDebuggerUrl); break; } } catch {}
  await sleep(100);
}
await new Promise(r => ws.addEventListener('open', r, { once: true }));
let id = 0; const pending = new Map();
ws.addEventListener('message', ev => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } });
const send = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const harness = pathToFileURL(join(dirname(fileURLToPath(import.meta.url)), 'browser_harness.html')).href;
await send('Page.enable');
await send('Page.navigate', { url: `${harness}?w=${w}&h=${h}&t=${t}&j=${j}&n=${n}&img=${outRgba === '-' ? 0 : 1}` });
await sleep(800);
const b64 = readFileSync(wasm).toString('base64');
const r = await send('Runtime.evaluate', { expression: `JSON.stringify(runSeed(${JSON.stringify(b64)}))`, returnByValue: true });
if (r.result.exceptionDetails) { console.error(JSON.stringify(r.result.exceptionDetails)); process.exit(1); }
const v = JSON.parse(r.result.result.value);
const ver = await send('Browser.getVersion');
if (outRgba !== '-') writeFileSync(outRgba, Buffer.from(v.rgba, 'base64'));
writeFileSync(outTimes, JSON.stringify({ chrome: ver.result.product, times: v.times }));
ws.close(); chrome.kill();
console.log(`ok ${ver.result.product} frames=${v.times.length}`);
