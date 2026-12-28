<!--
  Un bouton des maquettes. `primary` : un seul par écran, aplat de la teinte, coin bas droit coupé à 45°.
  `bare` : sans contour. `small`, `large` : les deux autres hauteurs. `href` : un vrai lien, au même dessin.
-->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements'
  import type { IconName } from '../../../brand/v3/produits/web/symboles.js'
  import Icon from './Icon.svelte'

  let {
    kind = 'outline',
    size = 'normal',
    icon,
    end,
    href,
    disabled = false,
    el = $bindable(null),
    class: cls = '',
    children,
    ...rest
  }: Omit<HTMLButtonAttributes, 'size'> & {
    kind?: 'primary' | 'outline' | 'bare'
    size?: 'small' | 'normal' | 'large'
    icon?: IconName
    /** Un picto après le texte. */
    end?: IconName
    href?: string
    target?: string
    rel?: string
    download?: string | boolean
    el?: HTMLButtonElement | null
    children?: Snippet
  } = $props()
  let link: HTMLAnchorElement | null = $state(null)
  // Un seul `el` pour l'appelant : il s'en sert pour le focus et pour l'origine d'une surface.
  $effect(() => {
    if (link) el = link as unknown as HTMLButtonElement
  })
</script>

{#snippet inside()}{#if icon}<Icon name={icon} />{/if}{#if children}<span>{@render children()}</span>{/if}{#if end}<Icon name={end} />{/if}{/snippet}

{#if href !== undefined}
  <!-- Un lien impossible garde sa place et son nom, sans adresse. -->
  <a bind:this={link} href={disabled ? undefined : href} role={disabled ? 'link' : undefined} aria-disabled={disabled ? 'true' : undefined} class="kn-bt {kind} {size} {cls}" {...rest as HTMLAnchorAttributes}>{@render inside()}</a>
{:else}
  <button type="button" bind:this={el} class="kn-bt {kind} {size} {cls}" {disabled} {...rest}>{@render inside()}</button>
{/if}

<style>
  .kn-bt {
    --h: var(--kn-button-height);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.55em;
    max-width: 100%;
    min-height: var(--h);
    padding: 0 var(--kn-button-padding);
    border-radius: var(--kn-r-control);
    font-weight: 600;
    font-size: 15px;
    white-space: nowrap;
    text-decoration: none;
    color: var(--kn-text);
    background: none;
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    transition:
      background var(--kn-t-hover),
      box-shadow var(--kn-t-hover),
      color var(--kn-t-hover);
  }
  .kn-bt:hover {
    background: color-mix(in srgb, var(--kn-text) 8%, transparent);
  }
  .kn-bt:active {
    background: color-mix(in srgb, var(--kn-text) 15%, transparent);
  }
  .primary,
  .primary:hover,
  .primary:active {
    --c: var(--kn-fill);
    color: var(--kn-on-fill);
    box-shadow: none;
    border-radius: 6px 6px 0 6px;
    background: linear-gradient(315deg, transparent 7px, var(--c) 7.6px);
  }
  .primary:hover {
    --c: var(--kn-fill-hover);
  }
  .primary:active {
    --c: color-mix(in srgb, var(--kn-fill) 84%, #000);
  }
  .bare {
    box-shadow: none;
    padding: 0 var(--kn-button-bare-padding);
    font-weight: 550;
    color: var(--kn-text-second);
  }
  .bare:hover {
    color: var(--kn-text);
  }
  .small {
    font-size: 14.5px;
    padding: 0 var(--kn-button-small-padding);
  }
  .large {
    --h: var(--kn-button-large-height);
    font-size: 17px;
    padding: 0 var(--kn-button-large-padding);
  }
  .kn-bt:is([disabled], [aria-disabled='true']),
  .kn-bt:is([disabled], [aria-disabled='true']):hover {
    background: none;
    color: var(--kn-faint);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    cursor: default;
  }
  .bare:is([disabled], [aria-disabled='true']),
  .bare:is([disabled], [aria-disabled='true']):hover {
    box-shadow: none;
  }
  /* Un téléphone, une page agrandie : le texte passe à la ligne. */
  @media (max-width: 600px) {
    .kn-bt {
      white-space: normal;
      text-align: center;
      line-height: 1.2;
      padding-block: 6px;
    }
    .kn-bt > span {
      min-width: 0;
      overflow-wrap: anywhere;
    }
  }
  @media (forced-colors: active) {
    .kn-bt {
      border: 1px solid ButtonText;
    }
    .primary,
    .primary:hover {
      background: Highlight;
      forced-color-adjust: none;
    }
    .kn-bt:is([disabled], [aria-disabled='true']) {
      border-color: GrayText;
      color: GrayText;
    }
  }
</style>
