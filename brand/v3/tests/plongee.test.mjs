// La plongée des pages, sans navigateur : le calcul suit les mêmes scénarios
// que kybernow_rules::block, et donne aux programmes les entrées exactes des
// images de référence. Les rendus eux-mêmes : tools/bloc.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { RACINE, V3 } from "../tools/source.mjs";
import { Block } from "../produits/web/plongee.js";

const lignes = readFileSync(join(RACINE, "apps/core/rules/src/block/scenarios.txt"), "utf8").split("\n");

test("les scénarios du cœur", () => {
  let b, clock, f, nom, essais = 0;
  const place = ([x, y, side]) => ({ x, y, side }), taille = (w) => (w[0] === "none" ? null : w.map(Number));
  lignes.forEach((l, i) => {
    const [signe, quoi, ...w] = l.split(" "), v = w.map(Number), ou = `scenarios.txt, ligne ${i + 1} (${nom})`;
    if (signe === "@") {
      nom = quoi; clock = 0;
      b = new Block({ shape: w[0], tint: w[1], dark: w[2] === "dark", place: place(v.slice(3)) }); b.setSurface(v[6], v[7], v[8]);
    } else if (signe === "=") {
      const n = f.n, x = [n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[11], n[12], n[13], n[14], n[16], n[24], n[25], n[26], n[27], n[29], n[33] > 0 ? n[32] : 0, n[33], f.fade, f.cover], t = [quoi, ...w];
      x.forEach((a, k) => assert.ok(Math.abs(a - Number(t[k])) < 0.002 + Math.abs(a) * 1e-5, `${ou}, valeur ${k + 1} : ${a} au lieu de ${t[k]}`));
      assert.deepEqual([String(f.width), f.program, f.phase, String(+f.capture), String(+f.moving)], t.slice(x.length), ou); essais++;
    } else if (signe === "-") ({
      tick: () => { while (clock + 50 < v[0]) b.tick((clock += 50)); f = b.tick((clock = v[0])); }, jump: () => { f = b.tick((clock = v[0])); },
      picture: () => b.setPicture(taille(w)), stage: () => b.setStage({ x: v[0], y: v[1], width: v[2], height: v[3] }), surface: () => b.setSurface(...v), reduced: () => b.setReduced(true), fixed: () => b.setFixed(true),
      dark: () => b.setDark(w[0] === "on"), look: () => b.setLook(w[0], w[1]), alive: () => b.setAlive(w[0] === "on"), life: () => b.setLife(...v), part: () => b.setPart(...v), move: () => b.moveTo(place(v), v[3]), pointer: () => (w[0] === "none" ? b.pointer(null) : b.pointer(...v)),
      step: () => b.step(...v), beam: () => b.beam(...v), open: () => b.open(), video: () => b.videoReady(), close: () => b.close(v.length ? place(v) : undefined), startup: () => b.startup(w[0], place(v.slice(1)), place(v.slice(4))), still: () => b.setStill(w[0] === "on"), slow: () => { for (let k = 0; k < 8; k++) b.rendered(v[0]); },
    })[quoi]();
  });
  assert.ok(essais > 100, `${essais} images comparées`);
});

test("les entrées des images de référence", () => {
  const D = JSON.parse(readFileSync(join(V3, "produits/plongee/reference/reference.json"), "utf8")), [L, H] = D.taille;
  for (const { nom, valeurs: v, uniformes: u } of D.cas) {
    const b = new Block({ tint: v.teinte, dark: !v.jour, place: { x: v.x * L, y: v.y * H, side: (v.s * H) / 0.965 } });
    b.setSurface(L, H, 1); b.setVeil(v.voile); b.setAlive(!!v.vie); b.lean(...v.ptr, true); b.pose(v.feu, v.ouv); if (v.fond) b.setPicture(u.ir);
    const n = b.tick(0).n, pres = (a, x, q) => assert.ok(Math.abs(a - x) < 6e-4 * Math.max(1, Math.abs(x)), `${nom}, ${q} : ${a} au lieu de ${x}`);
    [[0, u.R[0], "R"], [1, u.R[1], "R"], [2, u.C[0], "C"], [3, u.C[1], "C"], [4, u.S, "S"], [5, u.feu, "feu"], [6, u.ouv, "ouv"], [7, u.vie, "vie"], [8, u.fond, "fond"], [9, u.voile, "voile"], [10, u.jour, "jour"], [11, u.cale, "cale"],
      [12, u.ptr[0], "ptr"], [13, u.ptr[1], "ptr"], ...u.teinte.map((x, i) => [16 + i, x, "teinte"]), ...u.encre.map((x, i) => [20 + i, x, "encre"]), [28, u.ir[0], "ir"]].forEach(([i, x, q]) => pres(n[i], x, q));
  }
});
