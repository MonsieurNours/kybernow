<!-- Une version de l'app attend : ce qu'elle apporte, en trois lignes tirées de ses notes, et « Mettre à jour ». -->
<script lang="ts">
  import { Button, Mark, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import type { Update } from '../lib/api'

  let { update, progress, from, onclose, oninstall }: {
    update: Update
    /** Le téléchargement en cours, en pour cent. */
    progress: number | null
    from: () => HTMLElement | null | undefined
    onclose: () => void
    oninstall: () => void
  } = $props()
  const f = (k: string, v = {}) => tx('link', `start.update.${k}`, v)
  /** Les premiers titres des notes (« - **Titre.** Suite »). */
  const news = $derived([...update.notes.matchAll(/^\s*[-*]\s+\*\*(.+?)\*\*/gm)].slice(0, 3).map((m) => m[1].replace(/\s*:\s*$/, '')))
  let open = $state(true)
  function leave() {
    if (!open) return
    open = false
    setTimeout(onclose, 380)
  }
</script>

<Surface {open} onclose={leave} {from} place="dialog" class="app-update" labelledby="update-t">
  <span class="tile" data-theme="dark" aria-hidden="true"><Mark product="link" /></span>
  <h2 id="update-t">{f('kybernowLinkIsReady', { v: update.version })}</h2>
  <p>{f('itInstallsInOneClick')}</p>
  {#if news.length}<ul>{#each news as n (n)}<li>{n}</li>{/each}</ul>{/if}
  <div class="acts">
    <Button kind="primary" size="large" disabled={progress !== null} onclick={oninstall}>{progress === null ? f('update2') : `${progress} %`}</Button>
    <Button size="large" onclick={leave}>{tx('link', 'start.common.later')}</Button>
  </div>
</Surface>

<style>
  .tile {
    display: inline-grid;
    place-items: center;
    width: 64px;
    height: 64px;
    margin-bottom: 18px;
    border-radius: 14.4px;
    font-size: 40px;
    background: linear-gradient(135deg, #1a222b, #05070a);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12);
  }
  h2 {
    font-size: 29px;
    letter-spacing: -0.024em;
  }
  p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  ul {
    display: grid;
    gap: 8px;
    margin-top: 16px;
  }
  li {
    position: relative;
    padding-left: 20px;
    color: var(--kn-text-second);
  }
  li::before {
    content: '';
    position: absolute;
    left: 1px;
    top: 0.5em;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--kn-accent);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 26px;
  }
</style>
