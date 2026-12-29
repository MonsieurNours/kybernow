// La jaquette choisie s'envole et prend la forme de la moitié de cristal du bloc, puis s'efface sur elle
// (docs/refonte-0.90, « Un titre lancé »). Rien n'attend ce geste : la connexion part en même temps.

const calm = matchMedia('(prefers-reduced-motion: reduce)')
const shape = (points: number[][]) => `polygon(${points.map(([x, y]) => `${x}% ${y}%`).join()})`

/** `art` : la jaquette à l'écran ; `block` : le centre et le côté du bloc, en points de la fenêtre. */
export function fly(art: Element | null, block: { x: number; y: number; side: number }, host: HTMLElement) {
  const from = art?.getBoundingClientRect()
  const image = art?.querySelector('img')
  if (!from?.width || !image || calm.matches) return () => {}
  const side = block.side * 0.9
  const x = block.x - side / 2
  const y = block.y - side / 2
  const box = document.createElement('div')
  box.className = 'kn-flight'
  Object.assign(box.style, { position: 'fixed', zIndex: '7', left: `${x}px`, top: `${y}px`, width: `${side}px`, height: `${side}px`, transformOrigin: '0 0', overflow: 'hidden', pointerEvents: 'none' })
  const picture = image.cloneNode() as HTMLImageElement
  picture.loading = 'eager'
  Object.assign(picture.style, { position: 'absolute', inset: '0', width: '100%', height: '100%', maxWidth: 'none', objectFit: 'cover' })
  box.append(picture)
  host.append(box)
  // Une seule boîte, du rectangle de la jaquette au triangle du cristal : le coin haut gauche rejoint la coupe.
  const start = shape([[0, 0], [100, 0], [100, 99], [99, 100], [0, 100]])
  const end = shape([[50, 50], [97, 4], [97, 87], [87, 97], [4, 97]])
  box.animate(
    [
      { transform: `translate(${from.left - x}px,${from.top - y}px) scale(${from.width / side},${from.height / side})`, clipPath: start, easing: 'cubic-bezier(.4,0,.1,1)' },
      { transform: 'none', clipPath: end },
    ],
    { duration: 430, fill: 'forwards' },
  )
  // L'image garde ses proportions pendant que la boîte change de forme.
  const keep = () => {
    if (!box.isConnected) return
    const r = box.getBoundingClientRect()
    const own = picture.naturalWidth / picture.naturalHeight || 1
    const now = r.width / r.height || 1
    picture.style.transform = `scale(${Math.max(1, now ? own / now : 1)},${Math.max(1, now / own)})`
    requestAnimationFrame(keep)
  }
  keep()
  let gone = false
  const leave = (ms: number) => {
    if (gone) return
    gone = true
    box.animate({ opacity: 0 }, { duration: ms, fill: 'forwards' }).finished.then(
      () => box.remove(),
      () => box.remove(),
    )
  }
  const late = setTimeout(() => leave(220), 430)
  /** Annulée en plein vol : elle s'efface où elle est. */
  return () => {
    clearTimeout(late)
    leave(120)
  }
}
