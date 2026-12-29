<!-- Les quatre profils : une seule plaque, taillée là où vous êtes. Chacun dit ce qu'il choisit. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { Button } from '$cristal'
  import { lang, tx, txs } from '$cristal/texts'
  import { marker, expand } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { step } from '../../../../cristal/lib/keys'
  import { PROFILES, type Codec, type Profile, type Room } from './model.svelte'

  let { room, onpick }: { room: Room; onpick: (p: Profile, el: HTMLElement) => void } = $props()
  const p = (k: string, v = {}) => tx('settings', `profils.${k}`, v)
  const LABEL: Record<Codec, string> = { hevc: 'HEVC', h264: 'H.264', av1: 'AV1', pyrowave: 'PyroWave' }
  const names = $derived(txs('settings', 'profils.noms'))
  const at = $derived(PROFILES.indexOf(room.s.profile))
  let group: HTMLElement
  // La plaque glisse vers le profil de départ, et suit sa taille ; un choix retouché l'efface.
  $effect(() => {
    void [at, lang(), room.plans, room.custom]
    void tick().then(place)
  })
  $effect(() => {
    const seen = new ResizeObserver(place)
    seen.observe(group)
    return () => seen.disconnect()
  })
  function place() {
    const el = group?.querySelector<HTMLElement>('.base')
    if (!el?.offsetWidth) return
    marker(group, el)
    group.querySelector(':scope > .kn-marker')?.classList.toggle('vide', room.custom)
  }
  const does = (v: Profile) => {
    const plan = room.plans[v]
    if (!plan) return v === 'auto' && !room.auto ? [p('aTester')] : ['', '']
    const colour = room.hdr?.shown && room.hdr.available && (room.s.hdr ?? true) && !plan.base.yuv444 ? 2 : plan.base.yuv444 ? 1 : 0
    return [`${LABEL[plan.base.codec]} · ${plan.mbps.toLocaleString(lang())} Mbit/s`, `${tx('settings', `value.couleurs.${colour}`)} · ${tx('settings', `value.transport.${plan.base.reliable ? 1 : 0}`)}`]
  }
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d) return
    e.preventDefault()
    const items = [...group.querySelectorAll<HTMLElement>('[role=radio]')]
    items[step(items.map(() => true), items.indexOf(document.activeElement as HTMLElement), d)]?.focus()
  }
  /** Se déplie quand un choix s'écarte du profil. */
  function unfold(el: HTMLElement) {
    void expand(el, true)
  }
</script>

<div class="rg-prof" class:perso={room.custom} role="radiogroup" aria-label={p('titre')} tabindex="-1" bind:this={group} onkeydown={key}>
  {#each PROFILES as v, i (v)}
    <button type="button" role="radio" aria-checked={i === at && !room.custom} class:base={i === at} tabindex={i === at ? 0 : -1} onclick={(e) => onpick(v, e.currentTarget)}>
      <b>{names[i]}</b><span class="rg-ph">{p(`phrases.${i}`)}</span>
      <span class="rg-sp">{#each does(v) as line, k (k)}<i>{line}</i>{/each}</span>
    </button>
  {/each}
</div>
{#if room.custom && room.changed > 0}
  <div use:unfold>
    <div class="rg-perso" role="status">
      <b>{p('perso')}</b><span>{p('depuis', { p: names[at] })}, {room.changed > 1 ? p('ecart', { x: room.changed }) : p('ecart1')}</span>
      <Button size="small" icon="retour" onclick={() => room.back()}>{p('revenir', { p: names[at] })}</Button>
    </div>
  </div>
{/if}
