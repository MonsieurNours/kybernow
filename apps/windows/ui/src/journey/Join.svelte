<!--
  Rejoindre avec un code (partage, prêt ou invitation : la Station dit lequel). Venue par le relais, la demande attend
  l'accord de l'hôte, deux minutes au plus ; « Annuler » la retire chez lui.
-->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { Choice, Dot } from '$cristal'
  import { tx } from '$cristal/texts'
  import { invoke, shareQualities, type ShareJoinOutcome, type ShareJoined, type ShareQuality, type ShareWaitOutcome } from '../lib/api'
  import { sounds } from '../lib/sounds'
  import Entry from './Entry.svelte'
  import type { Look } from './look.svelte'
  import Stage from './Stage.svelte'
  import Wait from './Wait.svelte'

  let { code: given = '', link = null, onclose, onjoined, onborrow, oninvite }: {
    /** Le code d'un lien, déjà rempli. */
    code?: string
    /** Le lien `kybernow://join?…` : le code ne part qu'à l'ordinateur qu'il désigne. */
    link?: string | null
    onclose: () => void
    onjoined: (joined: ShareJoined, code: string) => void
    /** Un code de prêt : l'app emprunte avec ce ticket. */
    onborrow: (ticket: number) => void
    /** Le code d'une invitation : l'app demande son mot de passe. */
    oninvite: (ticket: number, computer: string) => void
  } = $props()

  const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
  let digits = $state(untrack(() => given.replace(/\D/g, '').slice(0, 6)))
  let name = $state('')
  let quality = $state<ShareQuality>('auto')
  let touched = { name: false, quality: false }
  let view = $state<'form' | 'waiting' | 'declined'>('form')
  let searching = $state(false)
  let error = $state<string | null>(null)
  /** Ce que la personne lit quand sa demande n'aboutit pas. */
  let no = $state({ title: '', lead: '' })
  type Refusal = { kind: string; text: string }
  let input: HTMLInputElement | null = $state(null)
  void invoke<{ name: string; quality: ShareQuality }>('share_defaults').then((d) => {
    if (!touched.name) name = d.name
    if (!touched.quality && shareQualities.includes(d.quality)) quality = d.quality
  }, () => {})

  /** La demande en attente chez l'hôte, et l'heure où elle s'arrête d'elle-même. */
  let wait: number | null = null
  let ends = 0
  let left = $state('')
  async function join() {
    if (digits.length !== 6 || searching) return
    searching = true
    error = null
    try {
      const r = await invoke<ShareJoinOutcome>('share_join', { code: digits, name, quality, link })
      // Partie entre-temps : rien ne s'ouvre, et l'hôte ne garde ni invité ni demande.
      if (gone) {
        if (r.kind === 'joined') invoke('share_return', { id: r.id }).catch(() => {})
        else if (r.kind === 'pending') invoke('share_cancel', { wait: r.wait }).catch(() => {})
      } else if (r.kind === 'joined') onjoined(r, digits)
      else if (r.kind === 'lend') onborrow(r.ticket)
      else if (r.kind === 'invite') oninvite(r.ticket, r.computer)
      else await follow(r.wait)
    } catch (e) {
      if (gone) return
      const { kind, text } = e as Refusal
      error = kind === 'no_share' ? f('join.noShareWithThisCode') : kind === 'full' ? f('join.thisShareIsFullFour') : text
      void sounds.play('snag')
    } finally {
      searching = false
    }
  }
  async function follow(id: number) {
    wait = id
    ends = Date.now() + 120_000
    view = 'waiting'
    const tick = () => {
      const s = Math.max(0, Math.ceil((ends - Date.now()) / 1000))
      left = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
    }
    tick()
    const timer = setInterval(tick, 1000)
    try {
      while (wait === id) {
        const r = await invoke<ShareWaitOutcome>('share_wait', { wait: id })
        if (wait !== id) {
          if (r.kind === 'joined') invoke('share_return', { id: r.id }).catch(() => {})
          return
        }
        if (r.kind === 'waiting') continue
        wait = null
        if (r.kind === 'joined') {
          void sounds.play('key')
          onjoined(r, digits)
        } else view = 'form'
        return
      }
    } catch (e) {
      // Refusée, sans réponse, ou relais muet : la raison du cœur, et de quoi redemander.
      if (wait === id) {
        wait = null
        const { kind, text } = e as Refusal
        no = kind === 'refused' ? { title: f('joinRefused.yourRequestWasDeclined'), lead: f('joinRefused.checkWithThePersonSharing') } : kind === 'expired' ? { title: f('joinNoAnswer.nobodyAnswered'), lead: f('joinNoAnswer.thePersonSharingDidntSee') } : { title: text.replace(/\.$/, ''), lead: '' }
        view = 'declined'
        void sounds.play('snag')
      }
    } finally {
      clearInterval(timer)
    }
  }
  function cancel() {
    const id = wait
    wait = null
    view = 'form'
    if (id !== null) invoke('share_cancel', { wait: id }).catch(() => {})
  }
  let gone = false
  onDestroy(() => {
    gone = true
    if (wait !== null) invoke('share_cancel', { wait }).catch(() => {})
    wait = null
  })
  const dark = (beam = 0, at: Look['at'] = 'journey'): Look => ({ at, life: 0, picture: null, beam })
</script>

{#key view}
  {#if view === 'form'}
    <Stage look={dark(0, 'near')} wide="near" title={f('join.joinWithACode')} lead={f('join.theCodeOfAShare')} onback={onclose} onsubmit={join} actions={[{ label: f('join.join'), main: true, submit: true, disabled: digits.length !== 6 || searching }]}>
      {#snippet body()}
        <div class="form">
          <div>
            <small class="label">{f('join.sixDigitCode')}</small>
            <div class="typed" class:bad={!!error}>
              <span class="code" aria-hidden="true">{#each [0, 1, 2, 3, 4, 5] as i (i)}{#if i === 3}<i class="gap"></i>{/if}<i class:here={i === digits.length}>{digits[i] ?? ''}</i>{/each}</span>
              <input bind:this={input} inputmode="numeric" autocomplete="one-time-code" aria-label={f('join.sixDigitCode')} aria-invalid={error ? true : undefined} aria-describedby="join-said" value={digits} oninput={(e) => ((digits = e.currentTarget.value.replace(/\D/g, '').slice(0, 6)), (e.currentTarget.value = digits), (error = null))} />
            </div>
            <p id="join-said" class="said" role="status">{#if searching}<Dot state="waiting" /> {f('join.lookingForTheShare')}{:else if error}<span class="error">{error}</span>{/if}</p>
          </div>
          <div class="who"><Entry label={f('join.yourName')} help={f('join.thePersonSharingWillSee')} maxlength={40} bind:value={name} oninput={() => (touched.name = true)} /></div>
          <div class="quality"><small class="label">{f('join.pictureQuality')}</small><Choice label={f('join.pictureQuality')} options={shareQualities.map((value, i) => ({ value, label: f(`join.qualities.${i}`) }))} value={quality} onpick={(q) => ((quality = q), (touched.quality = true))} /></div>
        </div>
      {/snippet}
    </Stage>
  {:else if view === 'waiting'}
    <Stage look={dark(0.5)} title={f('joinWaiting.yourRequestHasBeenSent')} lead={f('joinWaiting.thePersonSharingHasTo', { p: name })} onback={cancel} actions={[{ label: f('common.cancel'), run: cancel }]}>
      {#snippet body()}<Wait text={f('deviceAccess.waitingForTheirApproval')} more={f('joinWaiting.withNoAnswerTheRequest', { s: left })} />{/snippet}
    </Stage>
  {:else}
    <Stage look={dark()} title={no.title} lead={no.lead} onback={() => (view = 'form')} actions={[{ label: f('join.askAgain'), main: true, disabled: searching, run: join }, { label: f('common.backToHome'), run: onclose }]} />
  {/if}
{/key}

<style>
  .form {
    display: grid;
    gap: 20px;
  }
  .label {
    display: block;
    font-size: 14.5px;
    font-weight: 600;
    margin-bottom: 8px;
  }
  .typed {
    position: relative;
    width: max-content;
  }
  .code {
    display: inline-flex;
    gap: 5px;
    font: 500 32px/1 var(--kn-font-mono);
  }
  i {
    font-style: normal;
    display: grid;
    place-items: center;
    width: 1.42em;
    height: 1.86em;
    border-radius: 6px;
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  .gap {
    width: 0.3em;
    background: none;
    box-shadow: none;
  }
  .here {
    box-shadow: inset 0 0 0 2px var(--kn-accent);
  }
  .bad i:not(.gap) {
    box-shadow: inset 0 0 0 1.5px var(--kn-bad);
  }
  @media (forced-colors: active) {
    i:not(.gap) {
      border: 1px solid CanvasText;
    }
    .here:not(.gap) {
      border: 2px solid Highlight;
    }
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: text;
  }
  .typed:focus-within .code {
    outline: 2px solid var(--kn-accent);
    outline-offset: 6px;
    border-radius: 6px;
  }
  .said {
    min-height: 24px;
    margin-top: 12px;
    font-size: 15px;
  }
  .quality :global(.choice) {
    width: max-content;
    max-width: 100%;
  }
  .error {
    font-weight: 550;
    color: var(--kn-bad);
  }
  .quality {
    margin-top: -4px;
  }
  .who {
    max-width: 380px;
  }
</style>
