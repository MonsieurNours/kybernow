# Agrandir l'image à la taille de l'écran

[English](agrandissement.en.md) · Français

Quand l'image arrive plus petite que l'écran ou la fenêtre, KyberNow Link l'agrandit à ses pixels, puis la rend plus nette. Pour un ordinateur comme pour une console PlayStation.

Quand cela sert avec un ordinateur : « Définition » « Sur mesure », ou « Au plus 4K » sur un écran 6K ; image allégée quand le réseau ralentit ; définition ramenée en PyroWave.

La règle est dans le cœur (`apps/core/src/upscale.rs`), la même pour toutes les apps. L'app dit la taille de chaque image et ce que le dessin a coûté ; elle ne décide de rien.

## Ce que voit la personne

| Situation | Ce qui se passe |
|---|---|
| Image plus petite que l'écran | agrandie et plus nette, sans rien faire |
| À la taille de l'écran, plus grande, ou presque à sa taille | dessinée comme avant |
| La fenêtre change de taille | étirée pendant le geste, nette dès qu'elle s'arrête |
| L'appareil ne suit pas | coupé pour cette session, même si l'on change de profil ; un avis le dit une seule fois, l'aide du réglage aussi. Le rallumer soi-même lui redonne sa chance |
| L'appareil ne sait pas le faire | le réglage n'apparaît pas |

Deux réglages, propres à l'appareil et gardés par ordinateur : « Agrandir l'image à la taille de l'écran » et « Netteté » (0 à 100 % par pas de 5, 40 % d'office). Ils s'appliquent tout de suite et ne changent pas le profil.

**D'office, éteint en profil Jeu, allumé en Bureau, Max et Auto** (`upscale::on`) : le délai passe avant la netteté.

- « Personnalisé, à partir de Jeu » reste éteint : changer le débit à la main n'allume rien. Sans profil de départ connu, éteint aussi : dans le doute, on n'ajoute rien.
- Changer de profil en session applique la valeur d'office du nouveau profil. L'image est redessinée sur place, les lettres ne bougent pas.
- **Sur batterie, éteint tant que la personne n'a rien choisi** : le délai et l'autonomie passent avant. Le réglage dit « Éteint sur batterie. Vous pouvez l'allumer. » Rebranché, il revient. Les consoles suivent la même règle.
- **Le choix de la personne gagne toujours**, dans tous les profils, sur batterie et après une coupure, dès qu'elle touche à l'interrupteur. Il est gardé pour cet ordinateur. Depuis le panneau de la session ou depuis Réglages, l'image en cours suit tout de suite.
- Un invité, un ami ou un spectateur n'a pas ce réglage : il suit le profil Jeu, donc éteint.
- Une console n'a pas de profil. Elle garde son propre réglage, allumé d'office, sauf sur batterie.

### Sur Mac, pour l'instant

**Éteint d'office dans tous les profils**, le temps de l'essayer en session sur plusieurs écrans. Un écran peut se bloquer pendant une telle session ; la cause n'est pas encore prouvée, et rien ne dit si l'agrandissement y joue un rôle. Il ajoute du travail à la puce graphique : dans le doute, il attend.

Le réglage reste visible et la personne peut l'allumer. Les consoles PlayStation ne changent pas. La règle du cœur non plus : elle vaut pour les autres apps. Pour y revenir sur Mac : `upscales`, dans `Model.swift`.

## La règle

- **À partir de 1,2 fois**, ou de 1,5 fois pour une image déjà en 4K, dont les lettres ont deux pixels par point. En dessous, l'agrandissement durcit les contours sans rien rendre : l'image est simplement étirée. Une image 4K reste donc étirée sur un écran 5K.
- **La netteté suit l'agrandissement** : entière à partir du double, 30 % de la valeur choisie à 1,2 fois. Plus près de la taille de l'écran, les contours sont déjà francs.
- **Texte et jeu de la même façon.** À agrandissement égal, les mêmes valeurs conviennent aux deux : seul le rapport de taille compte.
- **Une taille doit tenir 0,15 s** avant d'être agrandie : rien n'est refait à chaque pas pendant que la fenêtre bouge. La première image n'attend pas.
- **Coupé tout seul** quand la puce graphique passe plus de 60 % du temps à dessiner, ou plus de 8 ms par image en médiane, trois secondes de suite. Tous les écrans de la session comptent ensemble : la puce est la même.
- **Pour une console, la limite suit la cadence** : 40 % du temps d'une image, donc 6,7 ms à 60 images par seconde, et jamais plus de 8 ms. On y joue, et l'agrandissement y est allumé d'office. Un M4 Max, à 5,4 ms au plus en 6K, reste en dessous.
- **Une seconde de moins de 20 images ne juge pas l'appareil si la puce est peu occupée** : devant un bureau presque immobile, elle tourne au ralenti et chaque image lui coûte plus. Occupée plus de 60 % du temps, c'est elle qui retient les images : la seconde compte.
- **Une coupure se retient pour cet appareil et ce profil, tant que la personne n'a rien choisi** (les consoles comptent pour un profil) : la session suivante commence éteinte, sans refaire les secondes lentes ni redire l'avis, et les réglages disent « Coupé tout seul : cet appareil n'allait pas assez vite. » Allumé par la personne, chaque session a sa chance : il peut se couper, avec son avis, sans que rien ne soit retenu. Passer l'interrupteur à « allumé » efface la coupure, session ouverte ou non. Une coupure arrivée sur batterie ne se retient pas.
- **Jamais avec un rendu par le processeur** (WARP, llvmpipe) : il serait toujours trop lent.

## Comment, sur Mac, iPhone, iPad et Apple TV

`apps/macos/KyberKit/Upscaler.swift`, trois passes dans la commande de l'image : couleurs à la taille reçue, MetalFX « spatial » jusqu'à la taille affichée, puis netteté (RCAS de FidelityFX, licence MIT). HDR compris : en PQ, MetalFX travaille en mode perceptuel ; en lumière linéaire, en mode HDR. L'image agrandie est gardée tant que la vidéo ne change pas : une barre qui s'anime sur une image immobile ne refait que la dernière passe. Sur l'Apple TV, à partir de tvOS 27.2, et en SDR seulement : en HDR, la couche vidéo du système agrandit elle-même.

La super-résolution de VideoToolbox a été écartée : sa version « à faible latence » refuse plus de 1280 pixels de côté, et l'autre prend 413 ms par image en 1080p.

## Comment, sur Windows

`apps/windows/src/upscaler.rs` et `upscale.hlsl` : FidelityFX Super Resolution 1.0 d'AMD (licence MIT, notice dans le fichier). Dans le tracé Direct3D 11 de l'image : couleurs à la taille reçue (8 bits en SDR, PQ 10 bits en HDR), agrandissement (EASU), puis la même netteté que sur Mac (RCAS). Allumé, les nuanceurs se compilent au départ de la session, hors du verrou de la carte ; allumé en cours de session, à côté, et l'image reste étirée d'ici là. Éteint, rien n'est compilé ni gardé sur la carte, et le tracé est celui d'avant. Le réglage ne se montre pas si la carte ne sait pas agrandir.

- Le temps de la carte se lit quelques images plus tard, sans jamais l'attendre, et sans les surfaces de l'app posées par-dessus.
- Une carte qui ne sait pas donner ce temps n'agrandit pas : rien n'arrêterait un PC qui ne suit pas.
- Essai hors ligne, sans fenêtre : `kybernow --upscale-test --cost`. Dans la VM Windows 11 (ARM64, le 01/01/2027) : lettres et traits plus proches de l'original que l'image étirée aux trois tailles essayées, en place au pixel près, couleurs et bandes noires gardées. La carte virtuelle ne donne pas de temps utilisable.
- **Pas essayé** : un vrai PC (coût, coupure), une vraie session, le HDR, plusieurs écrans.

## Comment, sur Linux

`apps/linux/src/device/upscaler.rs` et `src/native/upscale_gl.c` : FidelityFX Super Resolution 1.0 d'AMD (licence MIT, notice dans le fichier), en OpenGL ou OpenGL ES, dans le contexte du rendu de SDL. SDL pose l'image à sa taille, deux passes l'agrandissent (EASU) et la rendent plus nette, à la même échelle que sur Mac (RCAS), puis SDL copie le résultat à la place de l'image étirée.

- L'image agrandie est gardée tant qu'une autre n'arrive pas : un menu qui s'anime sur un bureau immobile ne refait rien.
- Rien n'est créé avant la première image agrandie ; éteint, ou quand l'image a la taille de l'écran, le tracé est celui d'avant.
- Une carte qui ne sait pas dire combien de temps elle dessine n'agrandit pas : rien n'arrêterait un appareil qui ne suit pas. Le réglage ne se montre alors pas.

## Comment, sur Android

`apps/android/jni/src/enlarge.rs` et `enlarge_gl.rs`, `apps/android/jni/shaders/fsr.glsl` : FidelityFX Super Resolution 1.0 d'AMD (licence MIT, notice dans le fichier), en OpenGL ES 3.

- **Éteint, le chemin est celui d'avant.** Le décodeur écrit droit dans la surface de l'écran ; l'agrandissement ne coûte que la lecture d'un drapeau par image. Rien n'est créé. C'est aussi le cas quand l'image a la taille de l'écran.
- **Allumé, le décodeur change de sortie sans se rouvrir** (`AMediaCodec_setOutputSurface`) : il écrit dans une file à part, que la puce graphique lit sans copie, et c'est elle qui dessine sur la surface. Ses nuanceurs se préparent sur un autre fil : l'image reste directe d'ici là. Se couper fait le chemin inverse, entre deux images, sans image clé ni écran noir.
- **Ce qui est compté** : du moment où le décodeur lâche l'image à la fin du travail de la puce, passage par la file compris. C'est le retard ajouté, et toutes ces puces savent le dire.
- **Les vrais pixels de l'écran** : un boîtier dessine souvent son interface en 1080p et sort en 4K. L'image est agrandie aux pixels de la sortie.
- **En HDR, pas encore** : aucun appareil ne l'a montré. L'image va droit à l'écran ; le réglage se montre grisé, avec « En HDR, l'image reste étirée. », et « Netteté » se cache. Le dessin est écrit (PQ sur 10 bits d'un bout à l'autre, si la puce a `GL_EXT_YUV_target` et une surface HDR10) ; pour l'essayer : `adb shell setprop debug.kybernow.agrandir_hdr 1`, puis relancer l'app.
- **PyroWave** : deux passes de plus dans le tampon de commandes de Vulkan (`kn_enlarge.h`), avec les mêmes nuanceurs, préparés sur un autre fil : l'image reste étirée d'ici là. Le décodage compte dans la mesure : c'est la même puce.
- **Un bureau immobile** n'envoie plus d'image : quand le réglage change, l'app en redemande une (PyroWave redessine la sienne).
- **Un téléviseur agrandit déjà lui-même**, sans retard, par une puce qui ne verrait plus passer l'image : l'agrandissement y reste éteint et le réglage ne s'y montre pas. L'app le reconnaît à ses entrées HDMI ou à son écran intégré.
- **Un boîtier** (Shield, box) ne montre le réglage que si sa sortie est au moins 1,2 fois plus grande que l'image. Réglé en 1080p, il laisse le téléviseur agrandir.
- **Une puce qui ne sait pas** (OpenGL ES 3 sans ce qu'il faut, rendu par le processeur) : le réglage ne se montre ni en session, ni dans les réglages.
- Sur batterie : Android le dit, et un boîtier n'y est jamais.
- **Vérifié** dans l'émulateur (Android 17, puce du Mac), par `apps/android/tests/agrandir/run.sh` : éteint, le décodeur ne quitte jamais l'écran ; allumer, éteindre et la coupure automatique en pleine session gardent le même décodeur, en H.264 et en HEVC ; un bureau immobile suit le réglage ; une page de texte ressemble plus à l'original agrandie qu'étirée, et garde ses couleurs, en OpenGL ES comme en Vulkan.
- **Une console** suit le même chemin et sa propre règle (`Upscale::console()`). Son réglage est dans sa page, rubrique Image.
- **Pas essayé** : une vraie console, un vrai appareil (coût, coupure), une vraie session, PyroWave en session, le HDR, la sortie 4K d'une Shield.

## Mesuré

Mac M4 Max, le 29/12/2026, par `apps/macos/tests/upscale/run.sh nettete` et `cout`. La référence est la même image, dessinée directement à la taille de l'écran.

**Ressemblance** avec la référence, de 0 à 1 (SSIM, sur les lettres et les contours), étirée puis agrandie à 40 % de netteté :

| Reçue → écran | Page de texte | Code, fond sombre | Jeu |
|---|---|---|---|
| 1080p → 4K | 0,827 → 0,901 | 0,814 → 0,879 | 0,783 → 0,826 |
| 1440p → 4K | 0,874 → 0,914 | 0,884 → 0,924 | 0,894 → 0,915 |
| 1080p → 1440p | 0,859 → 0,887 | 0,855 → 0,875 | 0,928 → 0,939 |
| 4K → 5K | 0,909 → 0,911 | 0,876 → 0,868 | – |

- Une image étirée garde de 45 à 80 % de la force des contours ; agrandie, de 89 à 120 %.
- 4K vers 5K : le texte n'y gagne rien, pour 4 ms de plus. La règle laisse donc l'image étirée.
- Après l'encodage de la Station (HEVC, 24 Mbit/s en 1080p), les gains sont les mêmes à 0,005 près.
- À 1,1 fois, l'image étirée ressemble davantage à la référence, en texte comme en jeu : d'où la limite de 1,2.
- Netteté à 100 % au double : liseré visible, et un jeu ressemble moins à la référence qu'étiré (0,706 contre 0,783).
- Jeu : deux images du dépôt, réduites puis agrandies du même rapport.

**Retard ajouté**, de l'appel de dessin à la fin du travail de la puce graphique, au rythme d'une session (médianes, 60 et 120 images par seconde, SDR et HDR) :

| Écran | Étirée | Agrandie | En plus |
|---|---|---|---|
| 2560 × 1440 | 0,6 à 0,7 ms | 1,7 à 1,8 ms | 1,1 ms |
| 3840 × 2160 | 0,7 à 0,9 ms | 3,0 à 3,4 ms | 2,4 ms |
| 5120 × 2880 | 0,8 à 0,9 ms | 3,6 à 5,0 ms | 4 ms |
| 6016 × 3384 | 1,0 ms | 4,4 à 5,4 ms | 4 ms |

Dans une vraie fenêtre de 1920 × 1080, de l'envoi à l'écran : 9,8 ms étirée, 10,2 ms agrandie. Un agrandisseur refait pour une nouvelle taille coûte 2 ms de plus, une fois.

La puce graphique règle sa vitesse sur le travail demandé : MetalFX seul prend 0,4 ms vers 4K quand elle tourne à plein, 2 ms au rythme d'une session. Un seuil en millisecondes jugeait donc mal : l'ancienne limite de 2 ms coupait l'agrandissement en 5K et en 6K sur ce même Mac.

HDR : une plage claire garde sa valeur à 0,2 % près avec la couche employée.

**Pas essayé** : une vraie session face à une Station, un Mac moins puissant, un iPhone, un iPad, une Apple TV, plusieurs écrans. Le simulateur n'a pas MetalFX : sur iPhone et iPad, ni le coût ni la netteté ne sont mesurés.

## API

Rust, un `Upscale` par session (`Upscale::console()` pour une console) :

| Moment | Appel |
|---|---|
| Au début, et à chaque changement, profil compris | `set(upscale::on(choix, profil, base, sur_batterie, coupure_retenue), netteté)` ; `choix` vaut `None` tant que la personne n'a rien touché |
| Avant de dessiner chaque image | `picture(écran, maintenant, reçue, affichée)` : `Plain`, `Wait(secondes)` ou `Sharp(netteté)` |
| Une image vient d'être agrandie | `drawn(maintenant, ms)`, sans la barre ni les panneaux : ne rien dire tant qu'ils sont ouverts ; vrai, une fois par session : montrer `State::cut_notice` |
| Il vient de se couper | `is_cut()` ; à retenir si rien n'est choisi et hors batterie. Windows et Linux : `enlarge::Cuts`, une liste pour toute l'app |
| Pourquoi il est éteint sans choix, pour les réglages | `rule::held(…)` et `held_text` ; Apple : `UpscaleRule.held` |
| La personne le rallume elle-même | `retry()`, jamais pour un changement de profil |
| L'aide sous le réglage | `state(écran).text(langue, fenêtre)` |
| La puce graphique ne sait pas faire | `unavailable()` |
| Avant la session, dans les réglages | `plan(reçue, écran)` |

Après `Wait`, redessiner la dernière image au bout du délai : un bureau immobile n'en envoie pas d'autre. Apple : `kn_upscale_*`, et dans KyberKit `SessionEngine.setUpscale`, `upscaleHelp`, `onUpscaleCut`.

## Pas encore là

- Téléviseurs LG et client web n'ont pas d'agrandisseur : ils étirent l'image, et le réglage ne s'y montre pas.
- Android : pour un ordinateur et pour une console, en SDR.
- Linux : pour un ordinateur et pour une console, en SDR. Une image HDR a sa propre surface, que rien n'agrandit encore : le réglage reste, grisé, avec « En HDR, l'image reste étirée. », et la netteté disparaît. Sur un Raspberry Pi, jamais : sa puce graphique n'en a pas la force.
- Windows : pour un ordinateur seulement. Une partie sur une console y est étirée, et le réglage ne s'y montre pas.
- Apple TV : pour une console seulement. Pour un ordinateur, le réglage reste caché : le téléviseur agrandit déjà l'image lui-même, et il faudrait d'abord mesurer.
