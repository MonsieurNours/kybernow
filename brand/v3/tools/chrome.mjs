// Pilote Chrome sans fenêtre par son protocole de débogage, sans aucun paquet
// npm : Node 22 ou plus (WebSocket intégré) et Google Chrome suffisent. Sert à
// tracer les images (images.mjs) et à relever les maquettes (planche.mjs).
// Un profil jetable : le Chrome de l'utilisateur n'est jamais touché.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";

const CHROMES = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser",
].filter(Boolean);

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml",
  ".webp": "image/webp", ".png": "image/png", ".json": "application/json", ".ttf": "font/ttf", ".woff2": "font/woff2" };

/** Sert un dossier sur la boucle locale ; rend { url, fermer }. */
export async function servir(racine) {
  const s = createServer(async (q, r) => {
    const p = normalize(decodeURIComponent(new URL(q.url, "http://x").pathname)).replace(/^(\.\.[/\\])+/, "");
    try {
      const d = await readFile(join(racine, p.endsWith("/") ? p + "index.html" : p));
      r.writeHead(200, { "content-type": TYPES[extname(p)] ?? "application/octet-stream", "cache-control": "no-store" });
      r.end(d);
    } catch { r.writeHead(404); r.end(); }
  });
  await new Promise((ok) => s.listen(0, "127.0.0.1", ok));
  return { url: `http://127.0.0.1:${s.address().port}`, fermer: () => s.close() };
}

const dodo = (ms) => new Promise((ok) => setTimeout(ok, ms));
/** Attend `quoi`, au plus `ms` ; rend faux si le délai passe. */
const auPlus = (quoi, ms) => { let t; return Promise.race([quoi, new Promise((ok) => { t = setTimeout(ok, ms, false); })]).finally(() => clearTimeout(t)); };

/** Ouvre Chrome ; rend { page, fermer }. `options` : des options de Chrome en plus. */
export async function chrome(options = []) {
  const bin = CHROMES.find((c) => existsSync(c));
  if (!bin) throw new Error("Google Chrome introuvable (variable CHROME pour un autre chemin)");
  const profil = mkdtempSync(join(tmpdir(), "kybernow-chrome-"));
  const p = spawn(bin, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profil}`, "--no-first-run", "--no-default-browser-check",
    "--hide-scrollbars", "--force-color-profile=srgb", "--disable-extensions", "--mute-audio", "--disable-breakpad", "--disable-crash-reporter", ...options, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  // « close » attend aussi les processus enfants, qui partagent la sortie d'erreur ; « exit », le premier seulement.
  const sorti = new Promise((ok) => p.on("exit", () => ok(true))), fini = new Promise((ok) => p.on("close", () => ok(true)));
  const adresse = await new Promise((ok, ko) => {
    let t = "";
    p.stderr.on("data", (d) => { t += d; const m = t.match(/ws:\/\/\S+/); if (m) ok(m[0]); });
    p.on("exit", () => ko(new Error("Chrome s'est arrêté : " + t.slice(0, 400))));
    setTimeout(() => ko(new Error("Chrome ne répond pas")), 20000).unref();
  });
  const ws = new WebSocket(adresse);
  await new Promise((ok, ko) => { ws.onopen = ok; ws.onerror = ko; });
  let n = 0;
  const attente = new Map(), ecoute = new Set();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id) { const a = attente.get(m.id); attente.delete(m.id); if (!a) return; m.error ? a.ko(new Error(m.error.message)) : a.ok(m.result); }
    else for (const f of ecoute) f(m);
  };
  // Un message de plusieurs mégaoctets se perd sans erreur : lire une grande réponse par tranches.
  // Chaque commande a son délai : une page qui se fige fait échouer l'outil au lieu de le bloquer.
  const envoie = (method, params = {}, sessionId) => new Promise((ok, ko) => {
    const id = ++n, t = setTimeout(() => { attente.delete(id); ko(new Error(`${method} : pas de réponse en 30 s`)); }, 30000);
    attente.set(id, { ok: (r) => { clearTimeout(t); ok(r); }, ko: (e) => { clearTimeout(t); ko(e); } });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });

  /** Une page de w × h points à la densité donnée. */
  async function page(w = 1280, h = 800, densite = 1) {
    const { targetId } = await envoie("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await envoie("Target.attachToTarget", { targetId, flatten: true });
    const c = (m, q) => envoie(m, q, sessionId);
    const erreurs = [];
    ecoute.add((m) => { if (m.sessionId === sessionId && m.method === "Runtime.exceptionThrown") erreurs.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text); });
    await c("Page.enable"); await c("Runtime.enable");
    const taille = (W, H, d = densite) => c("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: d, mobile: false });
    await taille(w, h);
    return {
      erreurs, taille,
      commande: c,
      media: (features) => c("Emulation.setEmulatedMedia", { features: Object.entries(features).map(([name, value]) => ({ name, value })) }),
      async va(url) {
        // Une adresse qui ne change que par son # ne recharge rien : on passe par une page vide.
        if (url !== "about:blank") await this.va("about:blank");
        const fini = new Promise((ok) => { const f = (m) => { if (m.sessionId === sessionId && m.method === "Page.loadEventFired") { ecoute.delete(f); ok(); } }; ecoute.add(f); setTimeout(ok, 15000).unref(); });
        await c("Page.navigate", { url }); await fini;
      },
      async js(expression) {
        const r = await c("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
        return r.result.value;
      },
      async photo(clip, scale = 1) {
        const r = await c("Page.captureScreenshot", { format: "png", captureBeyondViewport: !!clip, ...(clip ? { clip: { ...clip, scale } } : {}) });
        return Buffer.from(r.data, "base64");
      },
      fermer: () => envoie("Target.closeTarget", { targetId }),
    };
  }
  return {
    page,
    async fermer() {
      // Fin propre d'abord : Chrome arrête lui-même ses processus, qui écrivent encore dans le profil.
      try { ws.send(JSON.stringify({ id: ++n, method: "Browser.close" })); } catch { p.kill(); }
      if (!(await auPlus(sorti, 5000))) { p.kill("SIGKILL"); await auPlus(sorti, 5000); }
      // Un enfant peut survivre à Chrome (son rapporteur de plantage) et tenir la sortie d'erreur : on ne reste pas pour lui.
      await auPlus(fini, 1000); p.stderr.destroy(); p.unref();
      ws.close();
      // Un ménage raté laisse un dossier temporaire, il ne fait jamais échouer l'outil.
      for (let i = 1; ; i++) {
        try { rmSync(profil, { recursive: true, force: true }); break; } catch (e) {
          if (i === 10) { console.warn(`profil de Chrome laissé dans ${profil} : ${e.message}`); break; }
          await dodo(200);
        }
      }
    },
  };
}
