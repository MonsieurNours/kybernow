<!-- La dernière image d'un ordinateur, son bloc posé dans le coin. Sans image : l'encre et le bloc. -->
<script lang="ts">
  import { type Tint } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'

  let { picture, tint, off }: { picture: string | null; tint: Tint | 'rubis'; off: boolean } = $props()
</script>

<span class="vg" class:off>
  {#if picture}<img src={picture} alt="" draggable="false" />{:else}<span class="ink"></span>{/if}
  <BlockThumb {tint} {off} />
</span>

<style>
  .vg {
    position: relative;
    display: block;
    flex: none;
    width: 96px;
    height: 54px;
  }
  img,
  .ink {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: 10px;
    box-shadow:
      0 0 0 1px rgb(227 237 240 / 0.1),
      0 6px 18px rgb(5 7 10 / 0.28);
    transition:
      filter 0.3s,
      transform 0.32s var(--kn-ease-out);
  }
  .ink {
    background: #10151c;
  }
  .off :is(img, .ink) {
    filter: grayscale(0.85) brightness(0.5);
  }
  .vg :global(.thumb) {
    position: absolute;
    right: -9px;
    bottom: -9px;
    font-size: 34px;
    filter: drop-shadow(0 2px 6px rgb(5 7 10 / 0.5));
  }
  .vg :global(.thumb.stele) {
    right: -4px;
    bottom: -11px;
    font-size: 42px;
  }
</style>
