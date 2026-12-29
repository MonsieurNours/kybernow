<!--
  Le bouton flottant, pour une page qui le porte elle-même (client web) : un clic ouvre la barre à côté, un glissement le
  déplace, lâché avec élan il se range contre le bord ou le coin le plus proche, les flèches le mènent de place en place.
  Au repos il s'efface à moitié, jamais ses signes. L'app Windows le trace sans page.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'
  import { isCalm } from '../../../brand/v3/produits/web/mouvement.js'
  import { tx } from '../lib/texts.svelte'
  import Face from './Face.svelte'
  import type { Sign } from './Signs.svelte'

  /** De 0 à 1, dans la place libre. */
  export type FloatPlace = { x: number; y: number }

  let {
    place,
    onplace,
    onpress,
    ondrag,
    signs,
    tint,
    open = false,
    el = $bindable(null),
  }: { place: FloatPlace; onplace: (p: FloatPlace) => void; onpress: () => void; ondrag?: () => void; signs: Sign[]; tint: Tint | 'rubis'; open?: boolean; el?: HTMLButtonElement | null } = $props()

  const SIZE = 48
  const EDGE = 12
  /** Le ressort des maquettes, en 33 points. */
  const SPRING = `linear(${Array.from({ length: 33 }, (_, i) => {
    const x = (i / 32) * 7.2
    const [z, w] = [0.8, 0.6]
    return i === 32 ? 1 : (1 - Math.exp(-z * x) * (Math.cos(w * x) + (z / w) * Math.sin(w * x))).toFixed(4)
  }).join(',')})`
  let box: HTMLElement
  let width = $state(0)
  let height = $state(0)
  const free = $derived([Math.max(1, width - 2 * EDGE - SIZE), Math.max(1, height - 2 * EDGE - SIZE)] as const)
  let held = $state<{ left: number; top: number } | null>(null)
  let said = $state('')
  let resting = $state(false)
  let timer: ReturnType<typeof setTimeout>
  const left = $derived(held ? held.left : EDGE + place.x * free[0])
  const top = $derived(held ? held.top : EDGE + place.y * free[1])

  function awake() {
    resting = false
    clearTimeout(timer)
    timer = setTimeout(() => (resting = !open && !held && document.activeElement !== el), 2800)
  }
  $effect(() => {
    void open
    awake()
  })
  onMount(() => () => clearTimeout(timer))

  let drag: { id: number; x: number; y: number; left: number; top: number; moved: boolean; path: [number, number, number][] } | null = null
  let dragged = false
  const clamp = (v: number, a = 0, b = 1) => Math.max(a, Math.min(b, v))

  function down(e: PointerEvent) {
    if (e.button !== 0) return
    // Pas de focus au clic : Espace ou Entrée, tapés ensuite pour l'ordinateur, ne le rouvriraient pas.
    e.preventDefault()
    dragged = false
    el!.setPointerCapture(e.pointerId)
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, left, top, moved: false, path: [[e.timeStamp, e.clientX, e.clientY]] }
    awake()
  }
  function move(e: PointerEvent) {
    if (e.pointerId !== drag?.id) return
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y]
    if (!drag.moved && Math.hypot(dx, dy) < 5) return
    if (!drag.moved) ondrag?.()
    drag.moved = true
    drag.path = [...drag.path.slice(-5), [e.timeStamp, e.clientX, e.clientY]]
    held = { left: clamp(drag.left + dx, 4, width - SIZE - 4), top: clamp(drag.top + dy, 4, height - SIZE - 4) }
    awake()
  }
  function up(e: PointerEvent) {
    if (e.pointerId !== drag?.id) return
    const { moved, path } = drag
    drag = null
    dragged = moved
    if (!moved) return
    const [a, z] = [path[0], path.at(-1)!]
    const quick = e.timeStamp - z[0] < 80
    const dt = Math.max(16, z[0] - a[0])
    settle(quick ? (z[1] - a[1]) / dt : 0, quick ? (z[2] - a[2]) / dt : 0)
  }
  /** Lâché avec de l'élan, il va plus loin ; il se range contre le bord le plus proche, ou dans le coin s'il en est près. */
  function settle(vx: number, vy: number) {
    const [w, h] = free
    const x = clamp(left - EDGE + vx * 140, 0, w)
    const y = clamp(top - EDGE + vy * 140, 0, h)
    const [side, at] = ([[x, 'x', 0], [w - x, 'x', 1], [y, 'y', 0], [h - y, 'y', 1]] as [number, 'x' | 'y', number][]).sort((p, q) => p[0] - q[0])[0].slice(1) as ['x' | 'y', number]
    const next = { x: x / w, y: y / h, [side]: at }
    const other = side === 'x' ? 'y' : 'x'
    const room = other === 'x' ? w : h
    if (next[other] * room < 84) next[other] = 0
    else if ((1 - next[other]) * room < 84) next[other] = 1
    go(next)
  }
  function go(next: FloatPlace) {
    const from = [left, top]
    held = null
    onplace(next)
    const to = [EDGE + next.x * free[0], EDGE + next.y * free[1]]
    if (!isCalm()) el?.animate({ translate: [`${from[0] - to[0]}px ${from[1] - to[1]}px`, '0px 0px'] }, { duration: 560, easing: SPRING })
    const v = next.y < 0.02 ? 'top' : next.y > 0.98 ? 'bottom' : ''
    const c = next.x < 0.02 ? 'left' : next.x > 0.98 ? 'right' : ''
    const name = v && c ? v + c[0].toUpperCase() + c.slice(1) : v || c
    said = name ? tx('session', `position.${name}`) : ''
    awake()
  }
  function key(e: KeyboardEvent) {
    const d = ({ ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] } as Record<string, [number, number]>)[e.key]
    if (!d) return
    e.preventDefault()
    ondrag?.()
    const near = (v: number) => (v < 0.25 ? 0 : v > 0.75 ? 1 : 0.5)
    const next = { x: clamp(near(place.x) + d[0] * 0.5), y: clamp(near(place.y) + d[1] * 0.5) }
    // Le milieu de l'image n'est pas une place : on va jusqu'au bord.
    if (next.x === 0.5 && next.y === 0.5) d[0] ? (next.x = clamp(0.5 + d[0] * 0.5)) : (next.y = clamp(0.5 + d[1] * 0.5))
    go(next)
  }
  function click() {
    if (dragged) return void (dragged = false)
    onpress()
  }
  const label = $derived([tx('session', open ? 'common.closeTheSessionBar' : 'common.sessionMenuDragItOr'), ...signs.map((s) => s.label)].join('. '))
</script>

<div class="ks" data-theme="dark" data-tint={tint} bind:this={box} bind:clientWidth={width} bind:clientHeight={height}>
  <button
    type="button"
    class="ks-bouton"
    class:inv={open}
    class:tient={!!held}
    class:repos={resting}
    data-coin={place.x + place.y > 1 ? 'hg' : 'bd'}
    data-cote={place.x > 0.5 ? 'g' : 'd'}
    aria-expanded={open}
    aria-label={label}
    title={tx('session', 'common.sessionMenuDragItOr')}
    style:left="{left}px"
    style:top="{top}px"
    bind:this={el}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onpointerenter={awake}
    onfocus={awake}
    onblur={awake}
    onkeydown={key}
    onclick={click}
    oncontextmenu={(e) => e.preventDefault()}><Face {signs} {tint} /></button
  >
  <span class="kn-sr" aria-live="polite">{said}</span>
</div>
