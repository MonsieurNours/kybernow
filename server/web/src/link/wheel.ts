// Molette et pavé tactile du navigateur, ramenés à ce que lit le moteur de Kyber : des pixels, 120 par cran.

/** Pixels par ligne. Firefox compte trois lignes par cran ; le moteur divise par 120 (un cran pour
 * l'ordinateur) : à 40 px la ligne, un cran de Firefox fait un cran là-bas. À 16 px, la taille d'une ligne de
 * texte, il n'en ferait que 0,4. */
const LINE_PX = 40

/** Chrome et Edge sous Windows comptent 100 px par cran (100/3 par ligne, trois lignes par cran) : sans ce
 * rapport, un cran n'en faisait que 0,83 sur l'ordinateur, et dix crans huit. Le pavé tactile suit la même
 * échelle, comme dans une page. Ailleurs, Chrome compte déjà 120 px, ou des pixels d'écran (Mac). */
const WINDOWS_CHROMIUM = 120 / 100

/** Par quoi multiplier `deltaX` et `deltaY` d'un `WheelEvent` au `deltaMode` donné. */
export function wheelScale(mode: number, windowsChromium: boolean, pageHeight: number): number {
  // Les valeurs de WheelEvent.DOM_DELTA_LINE et DOM_DELTA_PAGE.
  if (mode === 1) return LINE_PX
  if (mode === 2) return pageHeight
  return windowsChromium ? WINDOWS_CHROMIUM : 1
}

/** Le sens horizontal qu'attend l'ordinateur : l'injecteur de Kyber sous Windows va vers la gauche quand `dx` est
 * positif, à l'inverse du protocole, de Linux et du Mac (docs/link-ui.md, « Molette »). La page vient toujours de la
 * Station : son système suffit, sans l'annonce que suivent les apps. */
export function wheelSign(platform: string): 1 | -1 {
  return platform === 'windows' ? -1 : 1
}
