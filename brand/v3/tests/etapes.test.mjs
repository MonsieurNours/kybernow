// Les étapes d'une connexion pour les pages, sans navigateur : le calcul suit
// les mêmes scénarios que kybernow_rules::steps. La marque dans une vraie
// page : tools/bloc/web/essais.mjs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { lis } from "../tools/maquette.mjs";
import { J, RACINE } from "../tools/source.mjs";
import { Steps } from "../produits/web/etapes.js";

test("les scénarios du cœur", () => {
  let s, v, k = 0, essais = 0;
  readFileSync(join(RACINE, "apps/core/rules/src/steps/scenarios.txt"), "utf8").split("\n").forEach((l, i) => {
    const [signe, ...w] = l.split(" "), ou = `scenarios.txt, ligne ${i + 1}`;
    if (signe === "@") s = new Steps(w[1], w[2] === "reduced");
    else if (signe === "=") { assert.deepEqual([String(v.current), String(+v.restarting), v.next < Infinity ? v.next.toFixed(0) : "jamais"], w, ou); k = 0; }
    else if (signe === "|") {
      const r = v.rows[k++], n = [r.now, r.done, r.plasterAccent, r.plasterFill, r.crystalAccent, r.crystalFill, r.line, r.light, r.from, r.to, r.noteAlpha];
      n.forEach((a, j) => assert.ok(Math.abs(a - Number(w[j])) < 0.0011, `${ou}, valeur ${j + 1} : ${a} au lieu de ${w[j]}`)); essais++;
      assert.deepEqual([r.state, r.label, r.note], w.slice(11), ou);
    } else if (signe === "-") ({ tick: () => { v = s.tick(Number(w[1])); }, frames: () => s.at("first_images"), picture: () => s.picture(), reduced: () => s.setReduced(w[1] === "on") })[w[0]]?.() ?? (["tick", "frames", "picture", "reduced"].includes(w[0]) || s.at(w[0]));
  });
  assert.ok(essais > 100, `${essais} lignes comparées`);
});

test("marque et temps égaux aux maquettes", () => {
  const css = lis("titres.css"), js = lis("link.js"), dem = lis("demarrage.js"), m = J.stepMark, t = J.motion.steps, c = (v) => String(v).replace(/^0\./, "."), cut = `M${m.cut[0].toFixed(3)} ${m.cut[1].toFixed(3)}L${m.cut[2].toFixed(3)} ${m.cut[3].toFixed(3)}`;
  for (const s of [`CX={boucle:${t.loop},mini:${t.hold},long:${t.slow},`, `d="${cut}"`, `viewBox="-${m.margin} -${m.margin} ${48 + 2 * m.margin} ${48 + 2 * m.margin}"`, `i?${t.beam}:pos.s?460:${t.firstBeam},E_SORT`, `B.vers({feu:1},CALME.matches?0:${t.end},E_TRAIT)`, `{duration:${t.end},fill:'forwards'}`]) assert.ok(js.includes(s), `link.js : ${s}`);
  for (const s of [`--non:${m.todoLight};--fait:${m.doneLight}`, `--non:${m.todoDark};--fait:${m.doneDark}`, `.cx-m{width:${m.size}em;height:${m.size}em`, `stroke-width:${m.outline};transition:fill-opacity ${c(t.next / 1000)}s var(--sortie)`, `stroke-width:${m.line.toFixed(3)};stroke-linecap:round`, `stroke-width:${m.light.toFixed(3)};stroke-dasharray:${m.lightLength} 140;stroke-dashoffset:${-m.lightFrom}`,
    `drop-shadow(0 0 ${m.glow[0]}px var(--gaine)) drop-shadow(0 0 ${m.glow[1]}px var(--gaine))`, `${t.pass * 100}%,100%{stroke-dashoffset:${-m.lightTo}}`, `cubic-bezier(${J.curves.wait.value.map(c).join()})`, `.cx-a{fill-opacity:${c(m.wash)};fill:var(--s)}`, `.cx-r{opacity:${c(m.lineAlpha)};stroke`, `.cx-r{opacity:${c(m.reducedLineAlpha)}}`, `opacity:0;transition:opacity ${c(t.note / 1000)}s`]) assert.ok(css.includes(s), `titres.css : ${s}`);
  assert.ok(dem.includes(`E_SORT(borne((x-420)/${t.beam}))`), "demarrage.js : le trait avance comme à la connexion");
});
