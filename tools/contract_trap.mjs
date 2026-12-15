// Run the contract_trap example's module and show what the host sees.
// Exits non-zero if any case behaves differently from what the contracts promise.
import { readFileSync } from "node:fs";

const bytes = readFileSync(process.argv[2]);
const { instance } = await WebAssembly.instantiate(bytes, {});
const { run, violated } = instance.exports;

const cases = [
  { n: 5, want: { value: 10 } },
  { n: -1, want: { violated: 1 } }, // require n >= 0.0
  { n: 60, want: { violated: 2 } }, // ensure result < 100.0
  { n: 7, want: { value: 14 } }, // gauge must reset after a trap
];
let bad = 0;
for (const { n, want } of cases) {
  let got;
  try {
    got = { value: run(n) };
  } catch {
    got = { violated: violated.value };
  }
  const ok = JSON.stringify(got) === JSON.stringify(want);
  if (!ok) bad++;
  console.log(`${ok ? "ok  " : "FAIL"} run(${n}) -> ${JSON.stringify(got)}`);
}
process.exit(bad ? 1 : 0);
