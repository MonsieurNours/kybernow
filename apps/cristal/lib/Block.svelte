<!--
  Le bloc vivant d'une page (docs/plongee.md, « Mode d'emploi »). À créer avec la page, jamais juste avant ou
  pendant une session : le premier dessin d'un bloc neuf retarde la vidéo. `onready` donne le moteur ; les
  gestes (ouvrir, fermer, étapes) s'appellent dessus.
-->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { BlockView, type Phase, type Place, type Shape, type Tint } from '../../../brand/v3/produits/web/plongee.js'
  import { blockUrl } from './BlockThumb.svelte'

  let {
    place,
    shape = 'block',
    tint,
    dark,
    alive,
    picture,
    follow,
    onready,
    onphase,
  }: {
    place: Place
    shape?: Shape
    tint: Tint
    dark: boolean
    alive: boolean
    picture: string | null
    /** Le bloc suit doucement le pointeur sur cet élément. */
    follow?: HTMLElement
    onready?: (view: BlockView) => void
    onphase?: (phase: Phase) => void
  } = $props()

  let el: HTMLElement
  let view: BlockView | null = $state.raw(null)
  /** Une toile neuve est noire : elle attend sa première image pour se montrer. */
  let drawn = $state(false)

  onMount(() => {
    const v = new BlockView(el, { place, shape, tint, dark, url: blockUrl })
    if (follow) v.follow(follow)
    v.onphase = (p) => onphase?.(p)
    v.onframe = () => {
      drawn = true
      v.onframe = undefined
    }
    view = v
    onready?.(v)
    return () => {
      view = null
      v.destroy()
    }
  })
  $effect(() => view?.block.setPlace({ ...place }))
  $effect(() => view?.block.setLook(shape, tint))
  $effect(() => view?.block.setDark(dark))
  $effect(() => view?.block.setAlive(alive))
  $effect(() => {
    const p = picture
    const v = view
    if (v) untrack(() => v.picture(p))
  })
</script>

<div class="block" class:drawn bind:this={el} aria-hidden="true"></div>

<style>
  .block {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    opacity: 0;
  }
  .drawn {
    opacity: 1;
  }
</style>
