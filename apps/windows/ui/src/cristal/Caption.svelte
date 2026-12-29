<!-- La barre de titre dessinée par l'app (fenêtre sans cadre) : le nom au milieu, comme dans les maquettes, et les trois boutons de Windows. -->
<script lang="ts">
  import { currentWindow } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'

  let { title = 'KyberNow Link', glass = false }: { title?: string; /** Posée sur la dernière image. */ glass?: boolean } = $props()
</script>

<header data-tauri-drag-region class:glass>
  <span data-tauri-drag-region>{title}</span>
  <div>
    <button type="button" aria-label={t('titlebar.minimize')} onclick={() => currentWindow().minimize()}><svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg></button>
    <button type="button" aria-label={t('titlebar.maximize')} onclick={() => currentWindow().toggleMaximize()}><svg viewBox="0 0 10 10"><path d="M.5.5h9v9h-9z" /></svg></button>
    <button type="button" class="close" aria-label={t('common.close')} onclick={() => currentWindow().close()}><svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" /></svg></button>
  </div>
</header>

<style>
  header {
    position: absolute;
    z-index: 10;
    inset: 0 0 auto 0;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13.5px;
    font-weight: 550;
    color: var(--kn-muted);
  }
  .glass {
    --kn-muted: #3e4b55;
  }
  :global([data-theme='dark']) .glass {
    --kn-muted: #c2ced3;
  }
  div {
    position: absolute;
    right: 0;
    top: 0;
    display: flex;
  }
  button {
    width: 46px;
    height: 40px;
    display: grid;
    place-items: center;
    color: var(--kn-text);
  }
  button:hover {
    background: color-mix(in srgb, var(--kn-text) 9%, transparent);
  }
  .close:hover {
    background: #c42b1c;
    color: #fff;
  }
  button:focus-visible {
    outline-offset: -3px;
  }
  svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
  }
</style>
