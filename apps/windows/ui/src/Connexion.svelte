<!--
  Connexion d'une session ouverte pendant qu'une autre tourne (plusieurs
  ordinateurs, docs/plusieurs-ordinateurs.md et docs/link-ui.md) : une fenêtre
  à la place de celle de la session, sur l'écran de la fenêtre active, avec le
  même passage que l'accueil (étapes, « La Station redémarre… », Annuler). À
  la première image, la fenêtre de la session se montre par-dessus et le
  passage s'ouvre ; l'app ferme ensuite cette fenêtre (src/ui.rs,
  `open_connexion`). Si la connexion échoue, le passage se referme et la
  raison reste, avec un seul bouton « Fermer », qui ferme la fenêtre. Fermer
  la fenêtre pendant la connexion, c'est « Annuler ».
  Partie sur une console PlayStation (`console` de `connexion_state`) : les étapes de la console
  (« Réveil de la console » quand elle dort), son nom et sa signature ; sa raison d'échec se lit telle quelle.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { theme } from '$cristal'
  import { tx } from '$cristal/texts'
  import { BlockThumb } from '$cristal/thumb'
  import { Steps } from '../../../../brand/v3/produits/web/etapes.js'
  import Connecting from './cristal/Connecting.svelte'
  import Journey from './cristal/Journey.svelte'
  import { layoutOf } from './cristal/layout'
  import { tintOf } from './cristal/tints.svelte'
  import { applyLang } from './lib/lang'
  import type { AppInfo, Computer, ConnexionView, Phase, ScreensEvent, Snapshot, StationRestarting, Summary } from './lib/api'
  import { guestComputer, invoke, listen } from './lib/api'
  import { t } from './lib/i18n/index.svelte'

  /** L'ordinateur de cette connexion (donné par l'app ; `?id=` dans l'imitation). */
  const id: string = (window as unknown as { __KN_SESSION?: string }).__KN_SESSION ?? new URLSearchParams(location.search).get('id') ?? ''

  let computer = $state<Pick<Computer, 'name' | 'preview' | 'fingerprint'> | null>(null)
  /** Session d'invité (KyberNow Share) : sa raison d'échec se lit telle quelle, pas d'ordinateur de l'app. */
  let guest = $state(false)
  /** Session d'emprunt (prêt de l'ordinateur) : « Préparation de l'ordinateur » en première étape. */
  let borrow = $state(false)
  /** Partie sur une console : ses étapes ; `wakes` : elle dort, « Réveil de la console » d'abord. */
  let ps = $state(false)
  let wakes = $state(false)
  let phase = $state<Phase['phase']>('preparing')
  let restarting = $state(false)
  let opening = $state(false)
  /** La connexion a échoué avant la première image : la raison. */
  let error = $state<string | null>(null)
  /** Ce que l'app sait nommer ; sinon la raison se lit sous un titre neutre. */
  let title = $state<string | null>(null)

  /** Connectée mais sans image encore : le passage attend la première (comme l'accueil). */
  const step = (p: Phase['phase']) => (p === 'streaming' && !opening ? 'first_images' : p)

  onMount(() => {
    const off = [
      listen<Phase>('session-status', (p) => {
        if (p.id !== id) return
        restarting = false
        if (ps && p.phase === 'preparing') wakes = true
        phase = step(p.phase)
      }),
      listen<StationRestarting>('session-station-restarting', (r) => {
        if (r.id === id) restarting = true
      }),
      listen<string>('session-shown', (s) => {
        if (s === id) opening = true
      }),
      // La connexion reprend en session : les étapes reviennent.
      listen<ScreensEvent>('session-replan', (r) => {
        if (r.id !== id) return
        opening = false
        restarting = false
        phase = 'preparing'
      }),
      listen<{ id: string; summary: Summary }>('session-ended', ({ id: ended, summary }) => {
        if (ended !== id || opening || !summary.error) return
        const e = (k: string) => tx('link', `errors.${k}`)
        const why = summary.cause === 'remote_off' ? 'remoteOff' : navigator.onLine ? null : 'network'
        title = why ? e(`${why}.title`) : null
        error = why ? e(`${why}.text`) : summary.error
      }),
      listen<string>('lang', (l) => applyLang(l)),
    ]
    // L'état du moment une fois les écoutes en place (rien ne passe entre deux).
    Promise.all(off).then(() => {
      invoke<ConnexionView | null>('connexion_state').then((v) => {
        if (!v) return
        phase = step(v.phase)
        restarting = v.restarting
        error = v.error
        borrow = v.borrow === true
        if (v.console) {
          ps = true
          wakes = v.console.wakes || v.phase === 'preparing'
          computer = { name: v.console.name, preview: null, fingerprint: v.console.name }
        }
        // Un invité : « Invité sur {nom} » à la place du nom d'un ordinateur de l'app.
        if (v.guest && v.title) {
          guest = true
          computer = guestComputer({ title: v.title, fingerprint: v.fingerprint ?? null })
        }
      }, (e) => console.error('connexion_state :', e))
      invoke<Snapshot>('snapshot').then((s) => {
        const known = s.computers.find((c) => c.id === id)
        if (known && !ps) computer = known
      }, (e) => console.error('snapshot :', e))
      invoke<AppInfo>('app_info').then((i) => applyLang(i.lang), (e) => console.error('app_info :', e))
    })
    return () => off.forEach((p) => p.then((f) => f()))
  })

  /** « Fermer » choisi : le message s'efface ; la fenêtre reste le temps d'un double clic (src/ui.rs). */
  let leaving = $state(false)

  /** « Annuler », ou « Fermer » sous un échec : l'app arrête la connexion ou ferme la fenêtre. */
  const close = () => {
    if (leaving) return
    if (error) leaving = true
    invoke('connexion_close')
  }

  // Les étapes, comme sur l'accueil : le cœur annonce, l'écran pose. Pas de bloc vivant ici : cette fenêtre s'ouvre
  // juste avant une session, où un bloc neuf retarderait la vidéo.
  let steps = $state.raw<Steps | null>(null)
  let awake: () => void = () => {}
  $effect(() => {
    if (!computer || steps) return
    steps = new Steps(ps ? (wakes ? 'asleep' : 'console') : 'computer', matchMedia('(prefers-reduced-motion: reduce)').matches)
  })
  $effect(() => {
    if (!steps) return
    steps.at(restarting ? 'restarting' : phase === 'preparing' ? 'preparing' : phase === 'connecting' || phase === 'reconnecting' ? 'connecting' : 'first_images')
    awake()
  })

  let width = $state(window.innerWidth)
  let height = $state(window.innerHeight)
  const layout = $derived(layoutOf(width, height))
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

{#if computer}
  <div class="kn" class:opening class:pictured={!!computer.preview} data-theme={theme.now} data-tint={ps ? 'rubis' : tintOf(id)}>
    {#if computer.preview}<img src={computer.preview} alt="" />{/if}
    <div class="ui" style:zoom={layout.unit} style:--left={layout.left} style:--top={layout.top}>
      {#if !ps}<span class="block"><BlockThumb tint={tintOf(id)} off={error !== null} /></span>{/if}
      {#if error}
        <Journey page={{ name: computer.name, dot: 'alert', title: title ?? t('app.connection_failed'), lead: error, actions: [{ label: tx('link', 'start.common.close'), main: true, disabled: leaving, run: close }] }} />
      {:else if steps && !opening}
        <Connecting name={computer.name} journey {steps} first={borrow ? t('lend.preparing') : undefined} oncancel={close} onwake={(f) => (awake = f)} />
      {/if}
    </div>
  </div>
{/if}

<style>
  .kn {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: filter 0.4s linear;
    filter: blur(14px) brightness(0.55);
    scale: 1.04;
  }
  [data-theme='light'] img {
    filter: blur(14px) brightness(1.1) opacity(0.4);
  }
  /* La première image est là : la fenêtre de la session se pose ici même. */
  .opening img {
    filter: none;
  }
  .ui {
    position: absolute;
    inset: 0;
  }
  .block {
    position: absolute;
    left: calc(var(--left) * 1px + 96px);
    top: calc(var(--top) * 1px + 204px);
    font-size: 400px;
  }
  .opening .ui {
    opacity: 0;
    transition: opacity 0.18s linear;
  }
  .pictured {
    --lead: var(--kn-text);
  }
</style>
