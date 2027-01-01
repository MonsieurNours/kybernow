<!-- À l'accueil de l'hôte : quelqu'un veut emprunter un de ses ordinateurs, ou un créneau va commencer. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Dot, Surface, TimeLeft } from '$cristal'
  import { tx } from '$cristal/texts'
  import { invoke, type HomeAsk } from '../lib/api'
  import { answerBy, noticeBy } from '../lib/arrivals'
  import { t } from '../lib/i18n/index.svelte'

  let { computer, ask, name, onclose }: { computer: string; ask: HomeAsk; name: string; onclose: () => void } = $props()
  const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
  const a = untrack(() => ask)
  let now = $state(Date.now() / 1000)
  const which = `${untrack(() => computer)} ${a.id ?? a.ends}`
  // Un créneau commence à son heure, même vu en retard ; une demande attend deux minutes ici.
  const ends = a.slot ? noticeBy(which, a.ends) : answerBy(which)
  let open = $state(true)
  let working = $state(false)
  let error = $state('')
  /** Elle peut arriver sous un clic déjà parti : rien pendant une demi-seconde. */
  let since = Infinity
  onMount(() => {
    since = performance.now()
    const timer = setInterval(() => (now = Date.now() / 1000), 500)
    return () => clearInterval(timer)
  })
  const left = $derived(Math.max(0, Math.ceil(ends - now)))
  const clock = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`)
  function leave() {
    if (!open) return
    open = false
    setTimeout(onclose, 380)
  }
  // Le temps est passé, ou la Station n'a plus cette demande : la question s'en va d'elle-même.
  $effect(() => {
    if (left === 0) untrack(leave)
  })
  async function answer(accept: boolean) {
    if (performance.now() - since < 500) return
    if (!a.id) return leave()
    working = true
    error = ''
    try {
      await invoke('lend_answer', { id: computer, request: a.id, accept, steam: a.steam })
      leave()
    } catch (e) {
      error = String(e)
    } finally {
      working = false
    }
  }
  const app = a.app && t(`share.app_${a.app}`)
  const who = $derived(a.away ? L('awayFromHome', { d: app || name }) : app)
</script>

<Surface {open} onclose={leave} role="alertdialog" hold place="dialog" class="lend-ask" labelledby="lend-ask-t">
  {#if a.slot}
    <p class="who"><Dot state="waiting" /><b>{L('sTimeSlot', { a: a.name })}</b></p>
    <h2 id="lend-ask-t">{L('theComputerIsLentTo', { t: clock })}</h2>
    <p>{L('yourSessionWillCloseNot')}</p>
  {:else}
    {#if who || name}<p class="who"><Dot state="waiting" /><span>{who || name}</span></p>{/if}
    <h2 id="lend-ask-t">{L('wantsToBorrowTheComputer', { a: a.name })}</h2>
    <p>{L('ifYouAcceptYourSession')}</p>
  {/if}
  <TimeLeft left={left / 120} wide />
  {#if error}<p class="kn-error" role="alert">{error}</p>{/if}
  <div class="acts">
    {#if a.slot}
      <Button kind="primary" size="large" onclick={() => performance.now() - since >= 500 && leave()}>{L('gotIt')}</Button>
      {#if a.id}<Button size="large" disabled={working} onclick={() => answer(false)}>{L('notThisTime')}</Button>{/if}
    {:else}
      <Button kind="primary" size="large" disabled={working} onclick={() => answer(true)}>{L('accept')}</Button>
      <Button size="large" disabled={working} onclick={() => answer(false)}>{L('decline')}</Button>
    {/if}
  </div>
</Surface>

<style>
  :global(.at-dialog > .surface.lend-ask) {
    width: min(480px, 100% - 40px);
    padding: 32px 34px 28px;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who span {
    color: var(--kn-muted);
  }
  .who b {
    font-weight: 600;
  }
  h2 {
    font-size: 29px;
    letter-spacing: -0.024em;
  }
  .who + h2 {
    margin-top: 8px;
  }
  h2 + p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 22px;
  }
</style>
