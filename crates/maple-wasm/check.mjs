// The wasm side of the check (`just wasm-check`): loads the module the website will load,
// compares its sweep with the native one byte for byte, and times the slowest 어빌리티 solve.
// usage: node check.mjs <wasm-bindgen out dir> <dir holding native-<part>.txt>

import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [pkgDir, checkDir] = process.argv.slice(2).map((dir) => resolve(dir));
const wasm = await import(pathToFileURL(join(pkgDir, "maple_wasm.js")).href);
wasm.initSync({ module: readFileSync(join(pkgDir, "maple_wasm_bg.wasm")) });

// The goal the native run found slowest, before anything else has run: the first call also
// reads the game data and is not yet optimised by the engine, as on a page just opened.
const [slowKeys, slowGrades] = readFileSync(join(checkDir, "slowest.txt"), "utf8").split(" ");
const timed = () => {
  const started = performance.now();
  wasm.ability_solve(slowKeys, slowGrades, false);
  return performance.now() - started;
};
const cold = timed();
const warm = Math.min(...Array.from({ length: 5 }, timed));
console.log(`wasm ability solve, slowest goal: first call ${cold.toFixed(1)} ms, then ${warm.toFixed(1)} ms`);

let failed = false;
for (let part = 0; part < wasm.sweep_parts(); part++) {
  const text = wasm.sweep(part);
    writeFileSync(join(checkDir, `wasm-${part}.txt`), text);
  const same = text === readFileSync(join(checkDir, `native-${part}.txt`), "utf8");
  failed ||= !same;
  const lines = text.split("\n").length - 1;
  console.log(`wasm part ${part}: ${lines} lines, ${same ? "same as native" : "DIFFERENT"}`);
}

// Answers that come from JavaScript strings, and a bad one: an error, not a trap.
const item = new wasm.ScrollItem("method=trace\npart=방어구\nlevel=200\nkind=30%\nfever=true\nhalf=true");
const report = item.report(0, 0, "");
console.log(report.summary.map((row) => `${row.label}: ${row.value}`).slice(0, 3).join("\n"));
report.free();
item.free();
try {
  new wasm.ScrollItem("method=trace\npart=없는 부위");
  failed = true;
  console.log("a bad answer did not throw");
} catch (error) {
  console.log(`bad answer -> ${error}`);
}

process.exit(failed ? 1 : 0);
