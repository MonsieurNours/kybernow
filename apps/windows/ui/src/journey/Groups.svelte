<!-- Les quatre groupes d'une empreinte : à comparer d'un coup d'œil avec ceux d'Admin. `null` : leur place seule. -->
<script lang="ts">
  let { fingerprint, small = false }: { fingerprint: string | null; small?: boolean } = $props()
  const groups = $derived(fingerprint === null ? Array<string>(4).fill('••••') : fingerprint.replace(/[^0-9a-f]/gi, '').toUpperCase().slice(0, 16).match(/.{4}/g) ?? [])
</script>

<span class="groups" class:small role="img" aria-label={fingerprint === null ? '' : groups.join(' ')}>{#each groups as g, i (i)}<i>{g}</i>{/each}</span>

<style>
  .groups {
    display: inline-flex;
    gap: 7px;
    font: 500 24px/1 var(--kn-font-mono);
    letter-spacing: -0.03em;
  }
  i {
    font-style: normal;
    padding: 0.52em 0.5em;
    border-radius: 8px;
    background: var(--kn-relief);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  .small {
    font-size: 13px;
    gap: 3px;
  }
  .small i {
    border-radius: 5px;
    padding: 0.45em 0.5em;
  }
</style>
