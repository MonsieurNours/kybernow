<!--
  Le bloc vivant d'une page (docs/plongee.md, « Mode d'emploi »). À créer avec la page, jamais juste avant ou
  pendant une session : le premier dessin d'un bloc neuf retarde la vidéo. `onready` donne le moteur ; les
  gestes (ouvrir, fermer, étapes) s'appellent dessus.
-->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { BlockView, type Phase, type Place, type Shape, type Tint } from '../../../brand/v3/produits/web/plongee.js'
  import { blockUrl } from './urls'

  let {
    place,
    at = '',
    glide = 480,
    shape = 'block',
    tint,
    dark,
    life,
    picture,
    follow,
    pictures = false,
    onready,
    onphase,
    fixed = false,
  }: {
    place: Place
    /** Le nom de cette place : quand il change, le bloc y glisse ; sinon (fenêtre redimensionnée) il y est tout de suite. */
    at?: string
    /** Le temps d'y glisser. */
    glide?: number
    shape?: Shape
    tint: Tint
    dark: boolean
    /** 1 : en ligne ; 0 : éteint ; entre les deux : une page d'attente ou d'échec. */
    life: number
    picture: string | null
    /** Le bloc suit doucement le pointeur sur cet élément ; il peut arriver après le bloc (`bind:this` d'un parent). */
    follow?: HTMLElement | null
    /** Le bloc en images (docs/plongee.md, « Repli », niveau 2) : la carte graphique reste à la page. À dire dès la création. */
    pictures?: boolean
    onready?: (view: BlockView) => void
    onphase?: (phase: Phase) => void
    /** Il s'entrouvre sans bouger (installateurs, test du profil Auto) : l'image reste entre ses deux moitiés. */
    fixed?: boolean
  } = $props()

  let el: HTMLElement
  let view: BlockView | null = $state.raw(null)
  /** Une toile neuve est noire : elle attend sa première image pour se montrer. */
  let drawn = $state(false)

  onMount(() => {
    const v = new BlockView(el, { place, shape, tint, dark, fixed: untrack(() => fixed), pictures: untrack(() => pictures), url: blockUrl })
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
  let was = untrack(() => at)
  $effect(() => {
    const to = { ...place }
    if (!view) return
    if (at !== was) view.block.moveTo(to, untrack(() => glide))
    else view.block.setPlace(to)
    was = at
  })
  $effect(() => {
    if (follow) view?.follow(follow)
  })
  $effect(() => view?.block.setLook(shape, tint))
  $effect(() => view?.block.setDark(dark))
  $effect(() => view?.block.setLife(life, 700))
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
