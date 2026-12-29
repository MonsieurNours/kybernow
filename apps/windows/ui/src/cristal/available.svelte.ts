// Ce que l'app sait faire aujourd'hui. Le seul endroit qui le dise : une fonction dessinée dans les
// maquettes de la 0.90 mais pas encore écrite reste invisible jusqu'à ce que sa ligne passe à vrai.
// La vitrine (développement) les montre toutes, pour les comparer aux maquettes.

export const available = $state({
  /** Jeux et apps à l'accueil (fonction 3). */
  titles: true,
  /** Recherche Ctrl+K (fonction 11). */
  palette: true,
  /** Cet appareil comme écran en plus (fonction 6). */
  extraDisplay: false,
  /** Continuer sur un autre appareil (fonction 7). */
  handoff: false,
  /** Connexion directe hors de chez soi (fonction 4). */
  directPath: false,
  /** Fin des sessions inactives (fonction 12). */
  idleEnd: false,
  /** L'écran suit la fenêtre (fonction 8). */
  followsWindow: false,
  /** Agrandissement net (fonction 10). */
  sharpUpscale: false,
  /** Vraie DualSense (fonction 5). */
  realDualSense: false,
  /** « Images par seconde » : le cœur suit la définition, sans choix à part. */
  frameRate: false,
  /** Sons de l'interface : attendus de leur lot. */
  sounds: false,
  /** Réglage du HDR en quatre étapes. */
  hdrSetup: false,
  /** Une page qui nomme les logiciels libres employés. */
  licences: false,
})
