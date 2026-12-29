<!--
  « Vous êtes toujours là ? » (docs/sessions-inactives.md) : au centre de l'image, avec le décompte. N'importe
  quelle action le lève ; « Rester » est là pour qui cherche quoi faire.
-->
<script lang="ts">
  import { t } from '../lib/i18n/index.svelte'
  import type { SessionIdle } from './idle.svelte'

  let { idle }: { idle: SessionIdle } = $props()
</script>

{#if idle.notice}
  <div class="still" role="alertdialog" aria-labelledby="still-title" aria-describedby="still-text">
    <h2 id="still-title" class="disp">{t('session.idle.title')}</h2>
    <p id="still-text">{idle.text}</p>
    <div class="row">
      <button type="button" class="primary" onclick={() => idle.stay()}>{t('session.idle.stay')}</button>
      <!-- Le décompte se voit ; un lecteur d'écran ne le relit pas chaque seconde. -->
      {#if idle.notice.left !== null}<span class="left" aria-hidden="true">{t('session.idle.left', { time: idle.clock })}</span>{/if}
    </div>
  </div>
{/if}

<style>
  .still {
    position: absolute;
    z-index: 30;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(420px, calc(100% - 32px));
    max-height: calc(100% - 32px);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px;
    border-radius: 20px;
    background: rgb(9 12 17 / 0.78);
    backdrop-filter: blur(26px) saturate(1.4);
    -webkit-backdrop-filter: blur(26px) saturate(1.4);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.1), inset 0 1px 0 rgb(255 255 255 / 0.07), 0 18px 50px -12px rgb(0 0 0 / 0.7);
  }

  h2 {
    font-size: 24px;
    line-height: 1.1;
    font-weight: 650;
    letter-spacing: -0.02em;
  }

  p {
    color: var(--muted);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    margin-top: 4px;
  }

  .left {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
