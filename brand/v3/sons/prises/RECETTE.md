# D'où viennent les prises

Des gestes sur de vraies matières, décrits à un générateur de bruitages puis découpés. Rien ne vient d'une banque de sons.

- **Modèle** : Stable Audio 3 Medium (Stability AI, poids ouverts), sur l'ordinateur de l'auteur, le 29/12/2026. Coût : 0 $.
- **Droits** : la [licence communautaire de Stability AI](https://stability.ai/community-license-agreement), lue le 29/12/2026, laisse les sons produits à la personne qui les produit. L'usage commercial du modèle est gratuit sous 1 million de dollars de revenus par an ; il demande de s'inscrire auprès de Stability AI.
- **Écarté** : ElevenLabs. Ses [conditions](https://elevenlabs.io/sound-effects-terms) interdisent de distribuer ses sons comme fichiers isolés, ce que ferait ce dépôt.
- **Fichiers** : 48 kHz, stéréo, FLAC. Le début et la durée de chaque extrait, en secondes dans la prise d'origine, sont dans `extraits.json` ; le nombre à la fin du nom de la prise est sa graine.

Chaque description finit par « extreme close microphone, small quiet room, dry foley recording », ou presque. Les gestes répétés tiennent dans une seule prise : la phrase « then a pause, several separate … » en donne une dizaine.

| Prise | Durée | Description |
|---|---|---|
| verre-ongle-201 | 8 s | A fingernail tapping once on a thick crystal block, several separate single taps, tiny clear click with a very short glass ring |
| platre-pose-202 | 8 s | A small heavy plaster block set down gently on a plaster slab, several separate single contacts, matte dull warm thud |
| verre-bord-302 | 8 s | A wet finger slowly rubbing the rim of a crystal wine glass, a single soft pure singing glass tone slowly swelling and fading |
| verre-doigt-304 | 8 s | A bent knuckle knocking once on a thick glass block, several separate single knocks, round solid glass sound |
| verre-clap-305 | 8 s | Two thick crystal blocks clapped together once, several separate single sharp glass clacks, short and dry |
| platre-doigt-306 | 8 s | A fingertip tapping once on a plaster block, several separate single light taps, matte dry warm tiny sound |
| platre-glisse-307 | 10 s | Two smooth plaster blocks sliding apart in one slow short movement, repeated several times, soft powdery matte friction |
| platre-toc-308 | 8 s | A bent knuckle knocking once on a thick plaster wall, several separate single knocks, warm round matte sound |
| platre-paume-309 | 8 s | The heel of a hand pressing once on a thick plaster slab, a soft muffled thump, several separate single thumps, dull and warm |
| platre-clap-310 | 8 s | Two small plaster tiles clapped together once, several separate single dry matte clacks, short |
| interrupteur-312 | 8 s | An old bakelite light switch flipped once, several separate single clicks, small solid mechanical snap |
| cle-laiton-313 | 8 s | A small key turning in an old brass lock, two small precise brass clicks, repeated several times |
| bois-toc-314 | 8 s | A bent knuckle knocking once on a solid oak board, several separate single knocks, warm round wooden sound |
| bois-clap-315 | 8 s | A small wooden film clapperboard snapped shut once, several separate single snaps, dry wooden clap |
| cristal-coupe-403 | 5 s | A thick heavy crystal bowl tapped gently once with a knuckle, one warm clear glass tone fading slowly to silence |
| laiton-coupe-405 | 5 s | A small thick brass bowl tapped softly once with a wooden stick, one warm short brass tone fading to silence |
| souffle-409 | 10 s | A gentle soft breath of air, one slow swelling whoosh that fades, repeated several times, smooth and quiet |
| bois-cran-411 | 8 s | A small wooden peg clicking into a notch once, several separate single tiny wooden ticks |

Trente et une prises en tout, environ deux cents gestes. Le tri s'est fait par la mesure : attaque de moins de 6 ms, bruit de fond à plus de 55 dB sous le choc, extinction, hauteur. Onze prises n'ont pas servi : gestes brouillés, frottements hachés, ou double emploi.
