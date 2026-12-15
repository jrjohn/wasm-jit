// Run the dsl_dates example's cells with a fake host clock and check golden values.
// The host writes local epoch ms into ld(4094) — the only clock a cell can see.
import { readFileSync } from "node:fs";

const dir = process.argv[2];
const DAY = 86400000;
// 2026-12-15 (Tue) 17:25 local
const NOW = 20802 * DAY + (17 * 60 + 25) * 60000;
const SAT = 20806 * DAY + 9 * 3600000; // 2026-12-19 (Sat) 09:00

async function load(name, now) {
  const slots = new Float64Array(32), coll = new Float64Array(4096);
  coll[4094] = now;
  const env = {
    sin: Math.sin, cos: Math.cos,
    get: i => slots[i | 0], set: (i, v) => { slots[i | 0] = v; },
    ld: i => coll[i | 0], sd: (i, v) => { coll[i | 0] = v; },
  };
  const { instance } = await WebAssembly.instantiate(readFileSync(`${dir}/${name}.wasm`), { env });
  return instance.exports;
}

const cases = [
  ["countdown", NOW, 0, 35],        // 17:25 → 18:00 = 35 分
  ["countdown", NOW + 3600000, 0, 1415], // 18:25 → 明天 18:00
  ["discount", NOW, 150, 135],
  ["discount", NOW, 80, 80],
  ["discount", NOW, -1, "violated 1"], // require price >= 0
  ["xmas", NOW, 0, 10],              // 12-15 → 12-25
  ["weekend", NOW, 0, 0],            // 星期二
  ["weekend", SAT, 0, 1],            // 星期六
];
let bad = 0;
for (const [name, now, x, want] of cases) {
  const ex = await load(name, now);
  let got;
  try { got = ex.run(x); } catch { got = `violated ${ex.violated?.value}`; }
  const ok = typeof want === "number" ? Math.abs(got - want) < 1e-9 : got === want;
  if (!ok) bad++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}(x=${x}) -> ${got} (want ${want})`);
}
process.exit(bad ? 1 : 0);
