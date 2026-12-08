// The wasm side of the check (`just wasm-check`): loads the module the website will load,
// compares its sweep with the native one byte for byte, and times the 어빌리티 solve.
// usage: node check.mjs <wasm-bindgen out dir> <dir holding native-<part>.txt>

import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [pkgDir, checkDir] = process.argv.slice(2).map((dir) => resolve(dir));
const wasm = await import(pathToFileURL(join(pkgDir, "maple_wasm.js")).href);
wasm.initSync({ module: readFileSync(join(pkgDir, "maple_wasm_bg.wasm")) });

let failed = false;
for (let part = 0; part < wasm.sweep_parts(); part++) {
  const started = performance.now();
  const text = wasm.sweep(part);
  const elapsed = performance.now() - started;
  writeFileSync(join(checkDir, `wasm-${part}.txt`), text);
  const same = text === readFileSync(join(checkDir, `native-${part}.txt`), "utf8");
  failed ||= !same;
  const lines = text.split("\n").length - 1;
  console.log(`wasm part ${part}: ${lines} lines, ${elapsed.toFixed(0)} ms, ${same ? "same as native" : "DIFFERENT"}`);
}

// Arguments that come from JavaScript strings, and a bad one: an error, not a trap.
console.log(wasm.jh_dump("방어구", 200, "30%", true, true, false, 0, 0, 0, 0, 0).split("\n").slice(0, 3).join("\n"));
try {
  wasm.jh_dump("없는 부위", 200, "30%", true, true, false, 0, 0, 0, 0, 0);
  failed = true;
  console.log("a bad argument did not throw");
} catch (error) {
  console.log(`bad argument -> ${error}`);
}

// The same goals examples/sweep.rs times.
const targets = "boss_damage,abnormal_status_damage,crit_rate";
const grades = ["legendary", "unique"];
for (const first of grades) {
  for (const second of grades) {
    for (const third of grades) {
      const combo = [first, second, third].join(",");
      let best = Infinity;
      for (let run = 0; run < 5; run++) {
        const started = performance.now();
        wasm.ability_solve(targets, combo, false);
        best = Math.min(best, performance.now() - started);
      }
      console.log(`wasm ability solve ${combo}: ${best.toFixed(1)} ms`);
    }
  }
}

process.exit(failed ? 1 : 0);
