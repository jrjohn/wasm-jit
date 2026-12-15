// Collect every cell source ("script" / "src" / "code" string fields that look like seed-language code)
// from the JSON files and directories given, deduplicate, and print one JSON string per line.
//   node tools/collect_cells.mjs <file-or-dir>... > cells.jsonl
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const seen = new Set();
const looksLikeCell = s => typeof s === "string" && s.length > 0 && s.length < 20000 && /[0-9a-z_)]\s*$/i.test(s.trim()) && !/[<>]\s*\/|function\s*\(|=>/.test(s);
function walk(v) {
  if (Array.isArray(v)) return v.forEach(walk);
  if (v && typeof v === "object") {
    for (const [k, x] of Object.entries(v)) {
      if ((k === "script" || k === "cell" || k === "draw") && looksLikeCell(x)) seen.add(x);
      walk(x);
    }
  }
}
function file(p) {
  try { walk(JSON.parse(readFileSync(p, "utf8"))); } catch { /* not JSON */ }
}
function any(p) {
  const st = statSync(p);
  if (st.isDirectory()) {
    for (const f of readdirSync(p)) if (f !== "node_modules" && f !== "target" && f !== ".git") any(join(p, f));
  } else if (p.endsWith(".json")) file(p);
}
for (const p of process.argv.slice(2)) any(p);
for (const s of [...seen].sort()) console.log(JSON.stringify(s));
console.error(`collected ${seen.size} distinct cell sources`);
