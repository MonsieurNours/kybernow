<!--
  Le bandeau sous les commandes de l'accueil, un seul à la fois : la mise à jour d'une Station, ou le compte
  KyberNow après un ajout. `arrow` : une mise à jour prête.
-->
<script lang="ts">
  import { Button, Icon, type IconName } from '$cristal'

  export type BandAction = { label: string; run: () => void; main?: boolean; disabled?: boolean }

  let { icon, title, text = '', actions = [], link, state = '' }: { icon: IconName | 'arrow'; title: string; text?: string; actions?: BandAction[]; /** À la suite du texte. */ link?: BandAction; state?: '' | 'busy' | 'failed' } = $props()
</script>

<section class="band {state}" role="status">
  {#if icon === 'arrow'}<i class="flag" aria-hidden="true"></i>{:else}<Icon name={icon} />{/if}
  <div>
    <b>{title}</b>
    {#if text}<small>{text}{#if link}<button type="button" onclick={link.run}>{link.label}</button>{/if}</small>{/if}
  </div>
  {#each actions as a (a.label)}<Button size="small" kind={a.main ? 'outline' : 'bare'} disabled={a.disabled} onclick={a.run}>{a.label}</Button>{/each}
</section>

<style>
  small button {
    margin-left: 0.5em;
    font-weight: 600;
    color: var(--kn-accent);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .band {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 734px;
    max-width: 100%;
    min-height: 52px;
    margin-top: 12px;
    padding: 5px 6px 5px 16px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--kn-surface) 86%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    text-shadow: none;
  }
  .band > :global(.kn-pic) {
    font-size: 17px;
    color: var(--kn-accent);
  }
  .failed > :global(.kn-pic) {
    color: var(--kn-bad);
  }
  .busy > :global(.kn-pic) {
    animation: turn 1.6s linear infinite;
  }
  @keyframes turn {
    to {
      rotate: 360deg;
    }
  }
  div {
    flex: 1;
    min-width: 0;
  }
  b,
  small {
    display: block;
    line-height: 1.3;
  }
  b {
    font-size: 15.5px;
    font-weight: 620;
  }
  small {
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .flag {
    flex: none;
    position: relative;
    width: 22px;
    height: 22px;
    border-radius: 5px;
    background: var(--kn-fill);
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 6px), calc(100% - 6px) 100%, 0 100%);
  }
  .flag::after {
    content: '';
    position: absolute;
    left: 7px;
    top: 8px;
    width: 7px;
    height: 7px;
    border: solid var(--kn-on-fill);
    border-width: 2px 0 0 2px;
    rotate: 45deg;
  }
</style>
