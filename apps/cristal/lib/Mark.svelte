<!-- Le symbole d'un produit : la moitié en cristal dit lequel. Sa taille : la police (1em). -->
<script lang="ts">
  import { mark, type Product, type Tint } from '../../../brand/v3/produits/web/symboles.js'

  let { product = 'link', tint = 'spectre', class: cls = '' }: { product?: Product; tint?: Tint; class?: string } = $props()
</script>

<span class="mark {cls}">{@html mark(product, tint)}</span>

<style>
  .mark {
    display: block;
    flex: none;
    width: 1em;
    height: 1em;
  }
  .mark :global(svg) {
    overflow: visible;
  }
</style>
