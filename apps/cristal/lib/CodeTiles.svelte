<!-- Un code en tuiles : une par signe, un blanc à la place d'une espace. Sa taille : la police. -->
<script lang="ts">
  let { code }: { code: string } = $props()
</script>

<span class="code" role="img" aria-label={code}
  >{#each [...code] as c, i (i)}{#if /\s/.test(c)}<i class="gap"></i>{:else}<i aria-hidden="true">{c}</i>{/if}{/each}</span
>

<style>
  .code {
    display: inline-flex;
    gap: 5px;
    color: var(--kn-text);
    font: 500 26px/1 var(--kn-font-mono);
  }
  i {
    font-style: normal;
    display: grid;
    place-items: center;
    width: 1.42em;
    height: 1.86em;
    border-radius: 6px;
    background: var(--kn-relief);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  .gap {
    width: 0.3em;
    background: none;
    box-shadow: none;
  }
  @media (forced-colors: active) {
    i:not(.gap) {
      border: 1px solid CanvasText;
    }
  }
</style>
