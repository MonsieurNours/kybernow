<!-- L'empreinte de cet ordinateur, en quatre groupes : à lire de vive voix à la personne qui l'ajoute de loin. -->
<script lang="ts">
  import { tx } from '$cristal/texts'
  import { data } from './data.svelte'

  /** Le prénom de l'ami ; vide : une invitation. */
  let { who = '' }: { who?: string } = $props()
  const groups = $derived((data.pairing?.fingerprint ?? '').replace(/^sha256:/i, '').replace(/[^0-9a-f]/gi, '').toUpperCase().slice(0, 16).match(/.{4}/g) ?? [])
</script>

{#if groups.length}
  <div class="prints">
    <p class="w-aide">{who ? tx('link', 'start.checkComputer.willAskYouForThese', { n: who }) : tx('link', 'start.checkComputer.youllBeAskedForThese')}</p>
    <p class="kn-code-text">{groups.join(' ')}</p>
  </div>
{/if}

<style>
  .prints {
    display: grid;
    gap: 6px;
    margin-top: 14px;
  }
</style>
