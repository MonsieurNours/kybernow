<!-- La barre de titre : celle de Windows, dont la fenêtre n'a pas de cadre ; sur Mac, le titre seul, à côté des vrais boutons de macOS. -->
<script lang="ts">
  import { tx } from './texts'
  import { mark } from '../../../../../brand/v3/produits/web/symboles.js'
  import { app } from './state.svelte'
  import { host, mode, send } from './bridge'

  const busy = $derived(app.installing || app.removing || (app.finished && app.passwordWait))
  const title = $derived(mode !== 'install' || (host.mac && ['permissions', 'removal', 'removed'].includes(app.screen)) ? tx('installer', 'station.installer.kybernowStation') : tx('installer', 'windowTitle'))
  /** Tirer la fenêtre par son titre, pas par ses boutons. */
  function drag(e: PointerEvent) {
    if (e.button === 0 && !(e.target as HTMLElement).closest('button')) send({ cmd: 'drag' })
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class:mac={host.mac} onpointerdown={drag}>
{#if host.mac}{title}{:else}
  <span class="name"><i aria-hidden="true">{@html mark('station', 'spectre')}</i>{title}</span>
  <span class="buttons">
    <button type="button" class="min" aria-label={tx('installer', 'minimize')} tabindex="-1" onclick={() => send({ cmd: 'minimize' })}></button>
    <button type="button" class="close" aria-label={tx('installer', 'close')} tabindex="-1" disabled={busy} onclick={() => send({ cmd: 'close' })}></button>
  </span>
{/if}
</header>

<style>
  header {
    position: relative;
    z-index: 6;
    display: flex;
    flex: none;
    align-items: center;
    height: 40px;
    padding-left: 14px;
    font: 400 13px/1 'Segoe UI Variable', 'Segoe UI', system-ui, sans-serif;
    color: var(--kn-muted);
  }
  .mac {
    justify-content: center;
    padding: 0;
    font: 500 13px/1 system-ui, sans-serif;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .name i {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 3.6px;
    background: var(--kn-tile);
    font-size: 14px;
  }
  .name :global(svg) {
    width: 1em;
    height: 1em;
  }
  .buttons {
    position: absolute;
    top: 0;
    right: 0;
    display: flex;
    height: 100%;
  }
  button {
    position: relative;
    width: 46px;
    height: 100%;
    border-radius: 0;
    color: inherit;
  }
  button:hover {
    background: color-mix(in srgb, var(--kn-text) 8%, transparent);
  }
  .close:hover:not(:disabled) {
    background: #c42b1c;
    color: #fff;
  }
  button::before,
  .close::after {
    content: '';
    position: absolute;
    left: 18px;
    top: 50%;
    width: 10px;
    height: 1px;
    background: currentColor;
  }
  .close::before {
    rotate: 45deg;
    scale: 1.2 1;
  }
  .close::after {
    rotate: -45deg;
    scale: 1.2 1;
  }
  button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  @media (forced-colors: active) {
    button::before,
    .close::after {
      background: ButtonText;
    }
  }
</style>
