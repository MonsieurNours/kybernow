<!-- Partir : la question ne vient que si partir arrête autre chose ; un ami choisit aussi de rendre l'ordinateur. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import Btn from './Btn.svelte'
  import type { Asks, LeaveFacts } from './facts'
  import Head from './Head.svelte'

  let { name, label, facts, ask, onclose }: { name: string; label: string; facts: LeaveFacts; ask: Asks; onclose: () => void } = $props()
  const s = (k: string, p?: Record<string, string | number>) => tx('session', k, p)
</script>

{#if facts.friend !== undefined}
  <Head title={s('leave.giveTheComputerBackTo', { n: facts.friend })} {onclose} />
  <div class="ks-corps" data-ends>
    <p class="ks-intro">{s('leave.disconnectingClosesTheSessionYou')} {s('leave.givingItBackEndsThe')}</p>
    <div class="ks-pied"><Btn icon="cle" label={s('leave.giveBackTheComputer')} onclick={() => ask({ do: 'give-back' })} /><Btn class="pr" label={s('common.disconnect')} onclick={() => ask({ do: 'leave' })} /></div>
  </div>
{:else}
  <Head title={s('leave.disconnectFrom', { n: name })} {onclose} />
  <div class="ks-corps">
    {#if facts.recording !== undefined}<p class="ks-intro">{s('recording.recording')} <span class="ks-m">{facts.recording}</span>. {s('leave.recordingStopsAndTheFile')}</p>{/if}
    {#if facts.guests}<p class="ks-intro">{s('leave.sharingStops', { n: s(facts.guests === 1 ? 'count.n1Guest' : 'count.guests', { n: facts.guests }) })}</p>{/if}
    <div class="ks-pied"><Btn label={s('leave.stay')} onclick={onclose} /><Btn class="pr" {label} onclick={() => ask({ do: 'leave' })} /></div>
  </div>
{/if}
