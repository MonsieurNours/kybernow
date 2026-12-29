<!-- Le logo d'un produit : symbole, « KyberNow », étiquette au coin coupé. `--logo` : sa taille, le côté du symbole. -->
<script lang="ts">
  import { type Product, type Tint } from '../../../brand/v3/produits/web/symboles.js'
  import Mark from './Mark.svelte'

  let { product = 'link', tint = 'spectre' }: { product?: Product; tint?: Tint } = $props()
  const label = $derived(product === 'kybernow' ? 'KyberNow' : `KyberNow ${product[0].toUpperCase()}${product.slice(1)}`)
</script>

<span class="logo" role="img" aria-label={label}>
  <span class="sym"><Mark {product} {tint} /></span>
  <span class="name" aria-hidden="true">{#if product !== 'kybernow'}<em>{product}</em>{/if}</span>
</span>

<style>
  .logo {
    display: inline-flex;
    align-items: flex-start;
    gap: 0.34em;
    font-size: var(--logo, 20px);
    line-height: 1;
    white-space: nowrap;
  }
  .sym {
    font-size: 1.042em;
    margin: -0.02em 0 0 -0.02em;
    flex: none;
  }
  .name {
    display: grid;
    grid-template-columns: auto auto;
    justify-content: start;
    font-stretch: 125%;
    letter-spacing: 0;
  }
  .name::before {
    content: 'Kyber';
    font-weight: 480;
  }
  .name::after {
    content: 'Now';
    font-weight: 720;
    grid-area: 1/2;
  }
  em {
    grid-area: 2/1/3/3;
    justify-self: end;
    margin: -0.02em 0.2em 0 0;
    font: 500 max(0.26em, 9px) / 1.42 var(--kn-font-mono);
    letter-spacing: 0.02em;
    text-transform: uppercase;
    background: var(--kn-line);
    color: var(--kn-text-second);
    border-radius: 0.08em;
    clip-path: polygon(1.42em 0, 100% 0, 100% 100%, 0 100%);
    padding: 0 0.38em 0 1.55em;
  }
</style>
