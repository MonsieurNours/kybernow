# Sons de l'interface 0.90

[English](sons.en.md) · Français

> **Proposition, à valider par l'auteur. Aucune app ne joue encore ces sons.** Il choisit d'abord une famille, ou un mélange, sur la page d'écoute [`brand/v3/sons/ecoute.html`](../brand/v3/sons/ecoute.html).

Huit sons courts, d'une seule famille : un bloc de cristal posé dans du plâtre. Ils partent de gestes sur de vraies matières (verre épais, plâtre, bois, laiton, un souffle d'air), coupés, accordés et dosés par [`brand/v3/sons/sons.py`](../brand/v3/sons/sons.py). Leur provenance, le modèle qui les a produits et sa licence : [`RECETTE.md`](../brand/v3/sons/prises/RECETTE.md).

| Famille | Matières |
|---|---|
| Cristal | Du verre épais que l'on touche et que l'on frotte |
| Plâtre | Du plâtre que l'on pose et que l'on fait glisser, un souffle d'air |
| Atelier | Le cristal et le plâtre, avec un peu de bois et de laiton |
| Synthèse | Aucune prise : la première version, entièrement calculée, gardée pour comparer |

## Qui joue quoi

| Son | Quand, exactement | Où |
|---|---|---|
| Passage | Le bloc commence à s'ouvrir (phase « ouverture » du [moteur](plongee.md)), pas au clic | Toutes les apps Link, client web |
| Retour | Le bloc commence à se refermer (phase « fermeture ») ; une session coupée par une panne joue Accroc à la place | Toutes les apps Link, client web |
| Toc toc | Une demande arrive : nouvel appareil, invité, emprunt. Une fois par demande, trois secondes d'écart au moins | L'appareil de l'hôte ; l'icône de la Station si personne n'est en session |
| Clé | L'accès est accepté | L'appareil qui attendait |
| Cran | Le choix change, à la manette ou à la télécommande | Android TV, LG, Linux, Steam Deck, Raspberry Pi ; Windows et Mac à la manette |
| Lampe | L'ordinateur que l'on réveille répond | L'app qui l'a réveillé |
| Clap | L'enregistrement a vraiment commencé, pas au clic | L'appareil qui l'a lancé |
| Accroc | Une connexion, un réveil ou une demande échoue, et l'écran le dit | L'app concernée |

Un son accompagne toujours quelque chose d'écrit à l'écran. Il n'est jamais la seule façon de l'apprendre.

## Règles

1. **Le réglage.** « Sons de l'interface », dans Général, avec « Vous pouvez les couper à tout moment. » Il vaut pour cet appareil et ne se synchronise pas. Coupé d'office, comme dans le plan et la maquette.
2. **Pendant une session, silence**, sauf Toc toc, 12 dB plus bas. Passage est le dernier son avant la session, Retour le premier après.
3. **Micro allumé : aucun son**, Toc toc compris. La demande s'affiche, et vibre si l'appareil le peut.
4. **Jamais deux à la fois.** Un nouveau son coupe l'ancien par un fondu de 8 ms. Cran ne coupe pas les autres : il se tait. Il ne se répète pas à moins de 60 ms.
5. **Pas de Cran au toucher, à la souris ni au clavier.** Pas de Cran non plus au bout d'une liste, quand rien ne bouge.
6. **Le mode silencieux gagne** : interrupteur de l'iPhone, « Ne pas déranger » pour l'icône de la Station, sonnerie coupée sur Android.
7. **Rien ne part vers l'ordinateur ni dans un enregistrement.** L'app joue ses sons sur une sortie à elle, jamais dans le moteur audio de la session. La Station, elle, capte tout ce que joue son ordinateur : son icône reste donc muette dès qu'une session est ouverte.
8. **Rien n'attend un son.** Fichiers lus au lancement, hors du fil de l'interface ; joués en moins de 20 ms, depuis un fil à part. Sortie absente ou occupée : on se tait, sans message ni nouvel essai. Jamais sur le chemin de l'image, du son de la session ou des boutons.
9. **Mouvement réduit** : les sons restent. Passage part avec le fondu.

Un casque Bluetooth ajoute son propre retard, souvent plus de 100 ms : les 20 ms se comptent jusqu'à la sortie de l'app.

## Vibration

Si l'appareil sait vibrer et si ses vibrations sont allumées. Jamais sur la manette pendant une session : elle appartient au jeu.

| Son | iPhone | Android |
|---|---|---|
| Passage, Retour | `impact(.soft)` à la pose de l'image | `PRIMITIVE_LOW_TICK` |
| Toc toc | deux `impact(.rigid)`, 150 ms d'écart | deux `PRIMITIVE_CLICK` |
| Clé, Lampe | `notification(.success)` | `EFFECT_CLICK` |
| Clap | `impact(.medium)` | `EFFECT_CLICK` |
| Accroc | `notification(.error)` | `EFFECT_DOUBLE_CLICK` |
| Cran | rien | rien |

La vibration suit son propre réglage : elle reste quand les sons sont coupés.

## Comment, app par app

| App | Moyen le plus simple | À savoir |
|---|---|---|
| Mac | `AVAudioPlayer`, un par son, `prepareToPlay()` au lancement | |
| iPhone, iPad | `AudioServicesPlaySystemSound` | Suit l'interrupteur silencieux et ne touche pas à la session audio, que la session met en `.playback`. Pas de volume : un second fichier de Toc toc, plus bas |
| Apple TV | `AVAudioPlayer` | Le système fait déjà entendre un déplacement : pas de Cran |
| Windows | Web Audio dans la page d'accueil ; `PlaySoundW` en mémoire pour Toc toc en session | L'accueil est une page, la session une autre fenêtre |
| Linux, Steam Deck, Raspberry Pi | Une sortie SDL à part, comme `device/chime.rs` | Tampon de 512 images, 11 ms. L'ouvrir au premier son, la fermer après 5 s de silence |
| Android, Android TV | `SoundPool`, usage `ASSISTANCE_SONIFICATION` | Suit la sonnerie coupée. Sur la télé, couper les sons de déplacement du système dans nos vues, sinon Cran s'entend deux fois |
| LG | Une sortie SDL, fermée avant la session | Vérifier d'abord que le téléviseur accepte deux sorties ; sinon, pas de Toc toc en session |
| Navigateur | Web Audio, `latencyHint: 'interactive'`, réveillé au premier clic | Avant ce clic, le navigateur retient le son : se taire |
| Icône de la Station | Le son de la notification : `UNNotificationSound` sur Mac, `PlaySoundW` et notification muette sous Windows, `sound-file` sous Linux | Seulement Toc toc, et aucune session ouverte |

Les huit WAV d'une famille pèsent environ 0,9 Mo, et 0,2 Mo en FLAC. Les pages et Android lisent le FLAC ; les autres prennent le WAV. Pas de MP3 ni d'AAC : ils ajoutent un silence au début.

## Durées et niveaux

Un fichier commence par le contact, sans silence. Passage a son second sommet vers 620 ms, quand l'image remplit l'écran.

| | Passage | Retour | Toc toc | Clé | Cran | Lampe | Clap | Accroc |
|---|---|---|---|---|---|---|---|---|
| Fichier, ms | 1040 | 920 | 380 | 660 | 58 | 680 | 300 | 520 |
| Mouvement du bloc, ms | 690 | 640 | | | | | | |

- Volume perçu : −24 LUFS sur les 200 ms les plus fortes, mesure pondérée K. Cran est 4 dB plus bas, parce qu'il revient souvent.
- Crête vraie : −6 dBTP au plus. Volume 1 dans l'app : le niveau est déjà dans le fichier.
- Les mesures de chaque son sont dans [`mesures.json`](../brand/v3/sons/mesures.json). La colonne « téléphone » est un modèle de petit haut-parleur, pas un vrai téléphone.

## Refaire les sons

```sh
python3 brand/v3/sons/sons.py            # sons, mesures et page d'écoute (numpy, ffmpeg)
python3 brand/v3/sons/sons.py --verifie  # recalcule et compare aux empreintes
```

Les prises sont dans le dépôt et les graines sont fixes. Une autre version de numpy peut changer un dernier chiffre, donc l'empreinte, sans que rien ne s'entende.

## À trancher

1. **La famille**, ou un son de l'une et un son de l'autre.
2. **Clap.** Un enregistrement commence toujours pendant une session, et la règle 2 le ferait taire à chaque fois. Proposition : le jouer comme Toc toc, 12 dB plus bas, une seule fois, puisque la personne vient de le demander. Il ne serait pas dans la vidéo.
3. **Coupés d'office ?** C'est ce que dit le plan. Dans ce cas, l'accueil pourrait les proposer une fois.
4. **Le son d'allumage de KyberNow Link OS** est plus ancien et d'un autre caractère. Le garder, ou le refaire dans la famille choisie.

## Ensuite

Une fois la famille choisie, ses huit fichiers vont dans `brand/v3/produits/sons`, sous empreinte comme les images, et les autres familles s'en vont avec leurs prises. Chaque app les branche dans son propre lot, avec un essai sur un vrai appareil.
