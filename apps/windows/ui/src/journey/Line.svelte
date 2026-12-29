<!-- Une ligne à choisir : ce qu'on voit, deux mots, et la suite. `strong` : la réponse attendue, avec son bouton. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Dot, Icon, type DotState, type IconName } from '$cristal'

  let { icon, picture, title, text, dot, action, note, away = false, strong = false, disabled = false, onpick = () => {} }: {
    icon?: IconName
    /** Une vignette ou un bloc à la place du picto. */
    picture?: Snippet
    title: string
    text?: string
    dot?: DotState
    /** Le bouton de la ligne forte. */
    action?: string
    /** Ce qui ne se choisit plus : « Déjà ajouté ». */
    note?: string
    /** Ouvre le navigateur. */
    away?: boolean
    strong?: boolean
    disabled?: boolean
    onpick?: () => void
  } = $props()
</script>

<button type="button" class:strong {disabled} onclick={onpick}>
  {#if picture}{@render picture()}{:else if icon}<span class="ico"><Icon name={icon} /></span>{/if}
  <span class="words"><b>{title}</b>{#if text}<small>{#if dot}<Dot state={dot} />{/if}<span>{text}</span></small>{/if}</span>
  {#if action}<em class="act">{action}</em>{:else if note}<em class="note">{note}</em>{:else}<span class="next"><Icon name={away ? 'biais' : 'suite'} /></span>{/if}
</button>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    min-width: 0;
    min-height: 68px;
    padding: 8px 18px 8px 16px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--kn-surface) 62%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    text-align: left;
    transition:
      background 0.2s,
      box-shadow 0.2s;
  }
  button:not(:disabled):hover {
    background: var(--kn-relief);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  button:disabled {
    cursor: default;
  }
  button > :global(.thumb) {
    font-size: 46px;
    margin: 0 -3px;
  }
  .ico {
    font-size: 19px;
    color: var(--kn-accent);
  }
  .words {
    flex: 1;
    min-width: 0;
  }
  b {
    display: block;
    font-weight: 620;
    font-size: 16.5px;
    line-height: 1.25;
  }
  small {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14.5px;
    line-height: 1.3;
    color: var(--kn-muted);
    margin-top: 2px;
  }
  .next {
    color: var(--kn-muted);
    font-size: 13px;
  }
  em {
    font-style: normal;
    font-weight: 600;
    font-size: 15px;
    white-space: nowrap;
  }
  .note {
    color: var(--kn-muted);
  }
  .strong {
    min-height: 78px;
    box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--kn-accent) 70%, transparent);
  }
  .act {
    padding: 12px 18px;
    border-radius: 6px 6px 0 6px;
    color: var(--kn-on-fill);
    background: linear-gradient(315deg, transparent 7px, var(--kn-fill) 7.6px);
  }
  .strong:hover .act {
    background: linear-gradient(315deg, transparent 7px, var(--kn-fill-hover) 7.6px);
  }
  @media (forced-colors: active) {
    button {
      border: 1px solid ButtonText;
    }
    .strong {
      border-width: 2px;
    }
    .act,
    .strong:hover .act {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }
  }
</style>
