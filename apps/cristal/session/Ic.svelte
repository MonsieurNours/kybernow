<!-- Un picto des commandes en session. Sa classe `ki-…` sert à la feuille (le rond est plein). -->
<script lang="ts" module>
  import { ICONS, type IconName } from '../../../brand/v3/produits/web/symboles.js'

  /** Les noms des maquettes de la session, vers ceux de brand/v3. */
  const NAMES = {
    image: 'displays', son: 'sound', muet: 'muet', micro: 'micro', microno: 'microno', cam: 'cam', camno: 'camno',
    commandes: 'commandes', partage: 'sessionPartage', clavier: 'sessionClavier', pad: 'pad', plein: 'plein', fin: 'sessionFin',
    cle: 'lend', bureau: 'texte', max: 'max', auto: 'auto', perso: 'reglages', globe: 'globe', stats: 'sessionStats', ordi: 'laptop',
    ok: 'ok', non: 'non', retour: 'retour', suite: 'suite', aide: 'aide', lire: 'lire', relance: 'update', vite: 'vite', oeil: 'oeil',
    invites: 'guests', rond: 'rond', reglages: 'reglages', bas: 'bas', tv: 'sessionTv', tablet: 'sessionTablet', phone: 'sessionPhone',
    laptop: 'laptop', plus: 'plus', lune: 'power', souris: 'souris2',
  } satisfies Record<string, IconName>
  export type SessionIcon = keyof typeof NAMES
</script>

<script lang="ts">
  let { name, class: cls = '' }: { name: string; class?: string } = $props()
</script>

<svg class="ks-ic {cls} ki-{name}" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[NAMES[name as SessionIcon] ?? 'aide']} /></svg>
