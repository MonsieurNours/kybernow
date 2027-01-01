<!-- « Est-ce bien {nom} ? » dans une fenêtre : les quatre groupes, que la personne au loin lit dans Admin. -->
<script lang="ts">
  import { Button } from '$cristal'
  import { tx } from '$cristal/texts'
  import Groups from './Groups.svelte'

  /** `who` : la personne à qui les demander, quand on sait son prénom. */
  let { id, name, who = '', fingerprint, error = null, working = false, onsame, onwrong }: { id: string; name: string; who?: string; fingerprint: string; error?: string | null; working?: boolean; onsame: () => void; onwrong: () => void } = $props()
  const s = (k: string, v = {}) => tx('link', `start.checkComputer.${k}`, v)
  // Arrivée sous un appui déjà parti : une demi-seconde sans rien prendre.
  const at = performance.now()
  const press = (run: () => void) => () => performance.now() - at >= 500 && run()
</script>

<h2 {id}>{s('isThisReally', { n: name })}</h2>
<p>{who ? s('askToReadYouThese', { n: who }) : s('askThePersonWhoInvited')}</p>
<div class="print"><Groups {fingerprint} /></div>
{#if error}<p class="no" role="alert">{error}</p>{/if}
<div class="acts"><Button kind="primary" size="large" disabled={working} onclick={press(onsame)}>{s('theyMatch')}</Button><Button size="large" disabled={working} onclick={press(onwrong)}>{s('theyreDifferent')}</Button></div>

<style>
  .print {
    margin: 18px 0 20px;
  }
  .no {
    margin-bottom: 14px;
    color: var(--kn-bad);
    font-weight: 550;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
</style>
