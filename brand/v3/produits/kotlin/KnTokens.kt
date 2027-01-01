// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
//
// Jetons de KyberNow 0.90 pour l'app Android et Android TV. Le calcul des gestes
// est dans le cœur (kybernow_rules::motion, docs/mouvement.md).

package fr.leslignesclaires.kybernow.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object KnTokens {
    enum class Tint { Spectre, Glacier, Rubis }
    /** Celles que l'on propose pour un ordinateur ; les autres sont réservées aux consoles. */
    val tintChoices = listOf(Tint.Spectre, Tint.Glacier)

    /** Toutes les couleurs d'un thème et d'une teinte. */
    data class Palette(
        /** Fond de l'app */
        val background: Color,
        /** Bande, champ, groupe de choix */
        val band: Color,
        /** Dalle, panneau */
        val surface: Color,
        /** Tuile de code, surface posée sur une autre */
        val relief: Color,
        /** Choix actif d'un groupe (style.css le force au blanc en clair) */
        val choiceActive: Color,
        /** Trait fin, bord de dalle, fond d'étiquette de logo */
        val line: Color,
        /** Bord de bouton, de champ */
        val lineStrong: Color,
        /** Texte */
        val text: Color,
        /** Texte secondaire, texte d'étiquette de logo */
        val textSecond: Color,
        /** Texte discret, choix inactif */
        val muted: Color,
        /** Bouton éteint, contour d'un état éteint */
        val faint: Color,
        /** En ligne */
        val ok: Color,
        /** Attention */
        val warn: Color,
        /** Erreur */
        val bad: Color,
        /** Moitié de plâtre du symbole */
        val plaster: Color,
        /** Lien, focus, repère */
        val accent: Color,
        /** Bouton principal, interrupteur allumé */
        val fill: Color,
        /** Bouton principal survolé */
        val fillHover: Color,
        /** Texte sur l'aplat */
        val onFill: Color,
        /** Gaine du trait de lumière */
        val sheath: Color,
        /** Trait de lumière d'un front */
        val beam: Color,
    )
    private val spectreLight = Palette(Color(0xFFF2F5F6), Color(0xFFE8EDEF), Color(0xFFFFFFFF), Color(0xFFF6F8F9), Color(0xFFFFFFFF), Color(0xFFD8E0E4), Color(0xFFC3CED4), Color(0xFF0B1117), Color(0xFF2F3B45), Color(0xFF55636E), Color(0xFF74828D), Color(0xFF138A4E), Color(0xFFA86A00), Color(0xFFC93A3A), Color(0xFFB9C4CA), Color(0xFF5340E6), Color(0xFF5340E6), Color(0xFF4331CC), Color(0xFFFFFFFF), Color(0xFF5340E6), Color(0xFF5340E6))
    private val spectreDark = Palette(Color(0xFF05070A), Color(0xFF090D12), Color(0xFF0E141A), Color(0xFF141B23), Color(0xFF141B23), Color(0xFF1E2832), Color(0xFF2B3742), Color(0xFFE3EDF0), Color(0xFFB4C2C9), Color(0xFF8A99A3), Color(0xFF65737E), Color(0xFF4CD68A), Color(0xFFF5B841), Color(0xFFFF6B6B), Color(0xFFE3EDF0), Color(0xFF9A8CFF), Color(0xFF6D5BFF), Color(0xFF7E6EFF), Color(0xFFFFFFFF), Color(0xFF6D5BFF), Color(0xFFF4F1FF))
    private val glacierLight = Palette(Color(0xFFF2F5F6), Color(0xFFE8EDEF), Color(0xFFFFFFFF), Color(0xFFF6F8F9), Color(0xFFFFFFFF), Color(0xFFD8E0E4), Color(0xFFC3CED4), Color(0xFF0B1117), Color(0xFF2F3B45), Color(0xFF55636E), Color(0xFF74828D), Color(0xFF138A4E), Color(0xFFA86A00), Color(0xFFC93A3A), Color(0xFFB9C4CA), Color(0xFF08779E), Color(0xFF08779E), Color(0xFF066385), Color(0xFFFFFFFF), Color(0xFF08779E), Color(0xFF08779E))
    private val glacierDark = Palette(Color(0xFF05070A), Color(0xFF090D12), Color(0xFF0E141A), Color(0xFF141B23), Color(0xFF141B23), Color(0xFF1E2832), Color(0xFF2B3742), Color(0xFFE3EDF0), Color(0xFFB4C2C9), Color(0xFF8A99A3), Color(0xFF65737E), Color(0xFF4CD68A), Color(0xFFF5B841), Color(0xFFFF6B6B), Color(0xFFE3EDF0), Color(0xFF5CC8E8), Color(0xFF5CC8E8), Color(0xFF7DD6F0), Color(0xFF05070A), Color(0xFF1F9CC4), Color(0xFFF1FBFF))
    private val rubisLight = Palette(Color(0xFFF2F5F6), Color(0xFFE8EDEF), Color(0xFFFFFFFF), Color(0xFFF6F8F9), Color(0xFFFFFFFF), Color(0xFFD8E0E4), Color(0xFFC3CED4), Color(0xFF0B1117), Color(0xFF2F3B45), Color(0xFF55636E), Color(0xFF74828D), Color(0xFF138A4E), Color(0xFFA86A00), Color(0xFFC93A3A), Color(0xFFB9C4CA), Color(0xFFB3286E), Color(0xFFB3286E), Color(0xFF951D59), Color(0xFFFFFFFF), Color(0xFFB3286E), Color(0xFFB3286E))
    private val rubisDark = Palette(Color(0xFF05070A), Color(0xFF090D12), Color(0xFF0E141A), Color(0xFF141B23), Color(0xFF141B23), Color(0xFF1E2832), Color(0xFF2B3742), Color(0xFFE3EDF0), Color(0xFFB4C2C9), Color(0xFF8A99A3), Color(0xFF65737E), Color(0xFF4CD68A), Color(0xFFF5B841), Color(0xFFFF6B6B), Color(0xFFE3EDF0), Color(0xFFFF8FC2), Color(0xFFC93A80), Color(0xFFD9498F), Color(0xFFFFFFFF), Color(0xFFD9498F), Color(0xFFFFF1F8))

    fun palette(dark: Boolean, tint: Tint = Tint.Spectre): Palette = when (tint) {
        Tint.Spectre -> if (dark) spectreDark else spectreLight
        Tint.Glacier -> if (dark) glacierDark else glacierLight
        Tint.Rubis -> if (dark) rubisDark else rubisLight
    }

    /** Couleurs qui ne changent ni avec le thème ni avec la teinte. */
    object Fixed {
        /** Cœur du trait du symbole, tous thèmes et teintes */
        val core = Color(0xFFF4F1FF)
        /** Les deux moitiés du symbole d'Admin, fond clair */
        val adminPlasterLight = Color(0xFF9AA8B1)
        /** Les deux moitiés du symbole d'Admin, fond sombre */
        val adminPlasterDark = Color(0xFF3A4652)
        /** Icône d'app, coin haut gauche du dégradé */
        val tileTop = Color(0xFF1A222B)
        /** Icône d'app, coin bas droit du dégradé */
        val tileBottom = Color(0xFF05070A)
        /** Moitié en cristal d'une icône d'app sous 32 px */
        val smallIconFill = Color(0xFF9A8CFF)
        /** Barre et panneaux en session, sur l'image (flou 26, saturation 1,25) */
        val sessionGlass = Color(0xE0090D12)
        /** Bord des panneaux en session */
        val sessionLine = Color(0x26E3EDF0)
        /** Fond d'un panneau en session pendant qu'un front avance : le flou est coupé */
        val sessionFrontFill = Color(0xF00A0E13)
        /** Voile sur la page derrière un dialogue, fond clair */
        val veilLight = Color(0x9405070A)
        /** Voile sur la page derrière un dialogue, fond sombre */
        val veilDark = Color(0xA305070A)
        /** Ombre d'un menu (descente 14, flou 26), posée sur sa couche : le front découpe le menu */
        val menuShadow = Color(0x4D05070A)
    }

    /** Un style : graisse (wght), largeur (wdth), taille en sp (null : celle de l'écran), interlettrage et interligne en part de la taille. */
    data class Style(val mono: Boolean, val weight: Int, val width: Float, val size: Float?, val relativeSize: Float?, val tracking: Float, val leading: Float?)
    object Text {
        /** Titres h1 à h3 ; la taille vient de l'écran */
        val title = Style(false, 640, 125f, null, null, -0.018f, 1.06f)
        /** Texte */
        val body = Style(false, 400, 100f, 16f, null, 0f, 1.45f)
        /** Gras dans le texte */
        val strong = Style(false, 620, 100f, null, null, 0f, null)
        /** Bouton */
        val button = Style(false, 600, 100f, 15f, null, 0f, null)
        /** Petit bouton */
        val buttonSmall = Style(false, 600, 100f, 14.5f, null, 0f, null)
        /** Grand bouton */
        val buttonLarge = Style(false, 600, 100f, 17f, null, 0f, null)
        /** Bouton sans contour */
        val buttonBare = Style(false, 550, 100f, 15f, null, 0f, null)
        /** Choix d'un groupe */
        val choice = Style(false, 550, 100f, 14.5f, null, 0f, null)
        /** Champ de saisie */
        val field = Style(false, 400, 100f, 16f, null, 0f, null)
        /** Nom d'un champ */
        val fieldLabel = Style(false, 600, 100f, 14f, null, 0f, null)
        /** Tuiles d'un code */
        val code = Style(true, 500, 100f, 26f, null, 0f, 1f)
        /** Codes, adresses, mesures dans une phrase */
        val measure = Style(true, 400, 100f, null, 0.86f, -0.02f, null)
    }

    object Radius {
        /** Pastille d'un interrupteur */
        val knob = 4.dp
        /** Bouton, choix actif, tuile de code */
        val control = 6.dp
        /** Interrupteur */
        val toggle = 7.dp
        /** Ligne survolée, avis en session */
        val row = 8.dp
        /** Groupe de choix, jaquette, bouton rond en session */
        val group = 9.dp
        /** Champ, panneau en session */
        val field = 10.dp
        /** Fenêtre, vignette */
        val window = 12.dp
        /** Panneau près de l'horloge, surfaces de la télé */
        val panel = 14.dp
        /** Dalle, carte, feuille */
        val card = 16.dp
        /** Voyant d'état */
        val dot = 2.dp
    }

    /** Côté du coin coupé à 45°, en bas à droite. */
    object Chamfer {
        /** Bouton principal */
        val primaryButton = 9.9.dp
        /** Avis en session, petites surfaces */
        val notice = 12.dp
        /** Pastille flottante */
        val sessionButton = 13.dp
        /** Barre et panneaux en session */
        val session = 16.dp
        /** Question au centre de l'image */
        val sessionCard = 22.dp
        /** Tiroir en session, téléphone et tablette (coin haut gauche) */
        val touchDrawer = 26.dp
        /** Test du profil Auto, grande feuille */
        val sheet = 28.dp
        /** Barre en session, télé */
        val tvSession = 30.dp
        /** Panneau en session, télé */
        val tvPanel = 34.dp
        /** Question au centre, télé */
        val tvCard = 40.dp
    }

    object Size {
        /** Bouton, hauteur minimale */
        val buttonHeight = 44.dp
        /** Bouton, marge de côté */
        val buttonPadding = 18.dp
        /** Petit bouton, marge de côté (même hauteur) */
        val buttonSmallPadding = 14.dp
        /** Grand bouton */
        val buttonLargeHeight = 54.dp
        /** Grand bouton, marge de côté */
        val buttonLargePadding = 28.dp
        /** Bouton sans contour, marge de côté */
        val buttonBarePadding = 12.dp
        /** Groupe de choix, marge autour des choix */
        val choicePadding = 3.dp
        /** Champ de saisie */
        val fieldHeight = 46.dp
        /** Champ, marge de côté */
        val fieldPadding = 14.dp
        /** Interrupteur */
        val toggleWidth = 46.dp
        /** Interrupteur */
        val toggleHeight = 26.dp
        /** Interrupteur, côté de la pastille */
        val toggleKnob = 18.dp
        /** Interrupteur, course de la pastille */
        val toggleTravel = 20.dp
        /** Contour du focus */
        val focusWidth = 2.dp
        /** Écart du contour du focus */
        val focusGap = 3.dp
        /** Épaisseur d'un picto sur sa grille de 24 */
        const val iconStroke = 1.6f
        /** Côté d'un picto, en part de la taille du texte */
        const val iconScale = 1.32f
        /** Côté du voyant, en part de la taille du texte */
        const val dotScale = 0.62f
    }

    object Curves {
        /** Ce qui arrive : ouvrir, passer, déplier, repère, cascade */
        val out = CubicBezierEasing(0.2f, 0.9f, 0.1f, 1f)
        /** Ce qui part : fermer, replier */
        val sym = CubicBezierEasing(0.6f, 0f, 0.2f, 1f)
        /** Le trait de lumière traverse la coupe du bloc */
        val beam = CubicBezierEasing(0.3f, 0f, 0.5f, 1f)
        /** Les moitiés du bloc s'écartent */
        val split = CubicBezierEasing(0.5f, 0.04f, 0.36f, 1f)
        /** Les moitiés du bloc se rejoignent */
        val join = CubicBezierEasing(0.35f, 0f, 0.2f, 1f)
        /** La lumière qui passe dans la coupe pendant une connexion */
        val wait = CubicBezierEasing(0.45f, 0f, 0.55f, 1f)
    }

    /** Durées en millisecondes, distances en dp (docs/mouvement.md). */
    object Motion {
        const val openMin = 250.0
        const val openPerPoint = 0.11
        const val openMax = 420.0
        val openCurve = Curves.out
        const val openStartAlone = 44.0
        const val openStartMin = 36.0
        const val openStartShare = 0.55
        const val itemsDuration = 260.0
        const val itemsDelayShare = 0.42
        const val itemsShift = 7.0
        const val itemsMaxCount = 40
        val itemsCurve = Curves.out
        const val closeDuration = 170.0
        val closeCurve = Curves.sym
        const val closeEndShare = 0.6
        const val swapDuration = 260.0
        val swapCurve = Curves.out
        const val swapLeaveDuration = 90.0
        const val swapLeaveShift = 18.0
        const val swapSizeThreshold = 1.0
        const val swapEnterDelay = 12.0
        const val swapEnterShift = 10.0
        const val expandOpen = 260.0
        val expandOpenCurve = Curves.out
        const val expandClose = 170.0
        val expandCloseCurve = Curves.sym
        const val expandEnterDelay = 40.0
        const val markerDuration = 240.0
        val markerCurve = Curves.out
        const val cascadeDuration = 240.0
        val cascadeCurve = Curves.out
        const val cascadeStep = 22.0
        const val cascadeMaxDelay = 220.0
        const val cascadeShift = 14.0
        const val cascadeMaxCount = 24
        const val reducedOpen = 120.0
        const val reducedClose = 90.0
        const val frontThickness = 2.0
        const val frontInset = 1.0
        const val frontFadeFrom = 0.5
        const val blockBeam = 360.0
        const val blockOpen = 690.0
        const val blockClose = 640.0
        const val blockCloseMinShare = 0.3
        const val blockBeamOff = 360.0
        const val blockReducedBeam = 0.0
        const val blockReducedOpen = 220.0
        const val blockReducedClose = 200.0
        const val blockWake = 700.0
        const val blockCrossfade = 420.0
        const val stepsLoop = 1600.0
        const val stepsPass = 0.82
        val stepsCurve = Curves.wait
        const val stepsNext = 240.0
        const val stepsBeam = 260.0
        const val stepsFirstBeam = 200.0
        const val stepsEnd = 120.0
        const val stepsHold = 180.0
        const val stepsSlow = 8000.0
        const val stepsNote = 300.0
        const val componentHover = 200.0
        const val componentEnter = 320.0
    }

    /** La stèle d'une console (docs/plongee.md), en part de sa hauteur ; durées en millisecondes. */
    object Stele {
        const val width = 0.6f
        const val half = 0.8f
        const val radiusLarge = 0.075f
        const val radiusSmall = 0.02f
        const val topOffset = -0.02f
        const val topScale = 1.07f
        const val bottomOffset = -0.015f
        const val bottomScale = 1.05f
        const val hue = 64f
        const val saturate = 1.12f
        const val beamRest = 2f
        const val beamLit = 4f
        val beamRestColor = Color(0xFFFFF1F8)
        val beamLitColor = Color(0xFFFFFAFD)
        val beamGlow1 = Color(0xFFFFF1F8)
        val beamGlow2 = Color(0xFFFF8FC2)
        val beamGlow3 = Color(0xFFD9498F)
        val beamOff = Color(0xFF05070A)
        const val smallImage = 0.84f
        const val smallRadiusLarge = 0.09f
        const val smallRadiusSmall = 0.03f
        const val smallCutTop = 0.2f
        const val smallCutBottom = 0.62f
        const val smallGap = 0.02f
        const val smallOff = 0.5f
        const val motionBeam = 300f
        const val motionOpen = 720f
        const val motionClose = 560f
        const val motionBeamOff = 300f
        const val motionPower = 1.7f
        const val motionTravel = 0.92f
        const val motionGrow = 1.7f
    }

    /** La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les moitiés du symbole et leur coupe, sur une grille de 48. L'état du moment vient de kybernow_rules::steps. */
    object StepMark {
        const val plaster = "M7 0L42.275 0C42.76 0 43.198 0.293 43.384 0.741C43.569 1.19 43.466 1.706 43.123 2.049L2.049 43.123C1.706 43.466 1.19 43.569 0.741 43.384C0.293 43.198 0 42.76 0 42.275L0 7C0 3.134 3.134 0 7 0Z"
        const val crystal = "M48 5.725L48 41C48 44.866 44.866 48 41 48L5.725 48C5.24 48 4.802 47.707 4.616 47.259C4.431 46.81 4.534 46.294 4.877 45.951L45.951 4.877C46.294 4.534 46.81 4.431 47.259 4.616C47.707 4.802 48 5.24 48 5.725Z"
        const val size = 1.24f
        const val margin = 2f
        const val outline = 3.4f
        val cut = floatArrayOf(4.5f, 43.5f, 43.5f, 4.5f)
        const val line = 4.5f
        const val light = 9.5f
        val glow = floatArrayOf(2f, 6f)
        const val lightLength = 20f
        const val lightFrom = -26f
        const val lightTo = 62f
        const val wash = 0.13f
        const val lineAlpha = 0.4f
        const val reducedLineAlpha = 0.6f
        val todoLight = Color(0xFF4D5963)
        val todoDark = Color(0xFFA5B3BC)
        val doneLight = Color(0xFF2F3B45)
        val doneDark = Color(0xFFD3DEE3)
    }

    /** Démarrage, en millisecondes depuis la première image de l'app (docs/mouvement.md). */
    object Startup {
        val normalWake = 0..200
        val normalBeam = 90..330
        val normalMove = 200..560
        val normalPicture = 240..600
        val normalHome = 330..640
        const val normalHomeShift = 10
        val firstMove = 60..420
        val firstHome = 200..560
        val titleWake = 0..200
        val titleText = 180..380
        const val titleReducedFade = 200
        const val slowSay = 2000
        const val slowOffer = 8000
    }

    /** Les signes des boutons de manette : grille de 24, trait de 2.2. */
    object ButtonSign {
        const val strokeWidth = 2.2f
        const val croix = "M6.5 6.5L17.5 17.5M17.5 6.5L6.5 17.5"
        const val rond = "M12 18.5C15.59 18.5 18.5 15.59 18.5 12C18.5 8.41 15.59 5.5 12 5.5C8.41 5.5 5.5 8.41 5.5 12C5.5 15.59 8.41 18.5 12 18.5Z"
        const val carre = "M6.5 6.5L17.5 6.5L17.5 17.5L6.5 17.5Z"
        const val triangle = "M12 5.5L19 17.5L5 17.5Z"
        const val lignes = "M5 7.5L19 7.5M5 12L19 12M5 16.5L19 16.5"
        const val cadres = "M4.5 4.5L14.5 4.5L14.5 14.5L4.5 14.5ZM9.5 17.5L9.5 19.5L19.5 19.5L19.5 9.5L17.5 9.5"
        const val veille = "M12 4L12 11.5M7.5 6.7C5.246 8.592 4.416 11.691 5.422 14.456C6.429 17.222 9.057 19.062 12 19.062C14.943 19.062 17.571 17.222 18.578 14.456C19.584 11.691 18.754 8.592 16.5 6.7"
        /** Ce que montre chaque appareil : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire. */
        val legend: Map<String, Map<String, String>> = mapOf(
            "deck" to mapOf("A" to "A", "B" to "B", "X" to "X", "Y" to "Y", "L1" to "L1", "R1" to "R1", "start" to "@lignes", "select" to "@cadres", "guide" to "…"),
            "xbox" to mapOf("A" to "A", "B" to "B", "X" to "X", "Y" to "Y", "L1" to "LB", "R1" to "RB", "start" to "@lignes", "select" to "@cadres", "guide" to "@veille"),
            "ps" to mapOf("A" to "@croix", "B" to "@rond", "X" to "@carre", "Y" to "@triangle", "L1" to "L1", "R1" to "R1", "start" to "@lignes", "select" to "Create", "guide" to "PS"),
            "switch" to mapOf("A" to "A", "B" to "B", "X" to "X", "Y" to "Y", "L1" to "L", "R1" to "R", "start" to "+", "select" to "−", "guide" to "@veille"),
            "tele" to mapOf("A" to "OK", "B" to "@retour", "start" to "@lignes"),
            "clavier" to mapOf("A" to "↵", "B" to "x.echap", "X" to "X", "Y" to "Y", "L1" to "[", "R1" to "]", "start" to "M", "select" to "C", "guide" to "V"),
        )
    }

    /** Les pictos : grille de 24, trait de 1.6, bouts droits (`PathParser().parsePathString(…)`). */
    object Icons {
        const val displays = "M3 4.5L21 4.5L21 16L3 16ZM9 20L15 20M12 16L12 20M14.5 7.5L9.5 13"
        const val ecran = "M3 4.5L21 4.5L21 16L3 16ZM9 20L15 20M12 16L12 20"
        const val sound = "M4 9.5L7.5 9.5L12 5.5L12 18.5L7.5 14.5L4 14.5ZM15.5 9C16.361 9.759 16.854 10.852 16.854 12C16.854 13.148 16.361 14.241 15.5 15M18 6.5C19.531 7.919 20.401 9.912 20.401 12C20.401 14.088 19.531 16.081 18 17.5"
        const val power = "M19.5 14C18.664 17.896 15.089 20.583 11.115 20.302C7.14 20.022 3.978 16.86 3.698 12.885C3.417 8.911 6.104 5.336 10 4.5C7.377 7.123 7.377 11.377 10 14C12.623 16.623 16.877 16.623 19.5 14Z"
        const val apps = "M4 4L11 4L11 11L4 11ZM13.5 4L20 4L20 11L13.5 11ZM4 13.5L11 13.5L11 20L4 20ZM20 13.5L13.5 20"
        const val guests = "M9 11.5C10.767 11.5 12.2 10.067 12.2 8.3C12.2 6.533 10.767 5.1 9 5.1C7.233 5.1 5.8 6.533 5.8 8.3C5.8 10.067 7.233 11.5 9 11.5ZM3.5 19.5L3.5 18C3.5 15.791 5.291 14 7.5 14L10.5 14C12.709 14 14.5 15.791 14.5 18L14.5 19.5M15.5 5.4C16.688 5.899 17.46 7.062 17.46 8.35C17.46 9.638 16.688 10.801 15.5 11.3M17.5 14.3C19.276 14.758 20.512 16.366 20.5 18.2L20.5 19.5"
        const val lend = "M8 15.8C10.154 15.8 11.9 14.054 11.9 11.9C11.9 9.746 10.154 8 8 8C5.846 8 4.1 9.746 4.1 11.9C4.1 14.054 5.846 15.8 8 15.8ZM11.9 12L21 12L21 16M17 12L17 15"
        const val recordings = "M3 6.5L15.5 6.5L15.5 17.5L3 17.5ZM15.5 10.5L21 7.5L21 16.5L15.5 13.5"
        const val update = "M19.5 12C19.502 15.565 16.995 18.639 13.502 19.353C10.009 20.067 6.497 18.223 5.1 14.944C3.703 11.664 4.808 7.854 7.742 5.83C10.677 3.807 14.631 4.128 17.2 6.6M19.5 3.5L19.5 7.5L15.5 7.5"
        const val home = "M3.5 11L16 4.5L20.5 8L20.5 20L3.5 20ZM9 20L9 14L14 14L14 20"
        const val access = "M8 15.8C10.154 15.8 11.9 14.054 11.9 11.9C11.9 9.746 10.154 8 8 8C5.846 8 4.1 9.746 4.1 11.9C4.1 14.054 5.846 15.8 8 15.8ZM11.9 12L21 12L21 16M17 12L17 15"
        const val network = "M4 4L10 4L10 9L4 9ZM14 15L20 15L20 20L14 20ZM4 15L10 15L10 20L4 20ZM7 9L7 15M10 17.5L14 17.5"
        const val security = "M12 3.5L19.5 6.3L19.5 11.5C19.5 15.8 16.5 18.8 12 20.5C7.5 18.8 4.5 15.8 4.5 11.5L4.5 6.3ZM15.5 8.5L8.5 15.5"
        const val help = "M14.5 4.2C12.809 4 11.138 4.711 10.11 6.068C9.082 7.426 8.85 9.226 9.5 10.8L3.8 16.5L7.5 20.2L13.2 14.5C14.774 15.15 16.574 14.918 17.932 13.89C19.289 12.862 20 11.191 19.8 9.5L16.8 12.5L13.8 11.8L13.1 8.8Z"
        const val devices = "M3 5L16 5L16 14L3 14ZM6.5 18L12 18M18 9L21.5 9L21.5 19L18 19Z"
        const val accounts = "M12 11.5C14.043 11.5 15.7 9.843 15.7 7.8C15.7 5.757 14.043 4.1 12 4.1C9.957 4.1 8.3 5.757 8.3 7.8C8.3 9.843 9.957 11.5 12 11.5ZM5 20L5 18.5C5 16.291 6.791 14.5 9 14.5L15 14.5C17.209 14.5 19 16.291 19 18.5L19 20"
        const val teams = "M4 20L4 9.5L12 4L20 9.5L20 20ZM9 20L9 16L15 16L15 20M9 11.5L10 11.5M14 11.5L15 11.5"
        const val sso = "M4 12L15 12M11.5 8.5L15 12L11.5 15.5M13 4L20 4L20 20L13 20"
        const val version = "M4 8.5L12 4L20 8.5L20 15.5L12 20L4 15.5ZM4 8.5L12 13L20 8.5M12 13L12 20"
        const val tv = "M2.5 5L21.5 5L21.5 16.5L2.5 16.5ZM7 20L9 16.5M17 20L15 16.5"
        const val tablet = "M4 5L20 5L20 19L4 19ZM18 11.5L18 12.5"
        const val phone = "M7.5 3L16.5 3L16.5 21L7.5 21ZM11 18.5L13 18.5"
        const val laptop = "M5 5.5L19 5.5L19 15.5L5 15.5ZM2.5 19L21.5 19L19 15.5L5 15.5Z"
        const val pad = "M7.5 7L16.5 7C17.931 7.114 19.243 7.836 20.104 8.984C20.965 10.132 21.292 11.595 21 13L20 17C19.798 17.727 19.205 18.278 18.465 18.426C17.726 18.574 16.966 18.293 16.5 17.7L14.5 15L9.5 15L7.5 17.7C7.034 18.293 6.274 18.574 5.535 18.426C4.795 18.278 4.202 17.727 4 17L3 13C2.708 11.595 3.035 10.132 3.896 8.984C4.757 7.836 6.069 7.114 7.5 7ZM8.5 9.5L8.5 12.5M7 11L10 11M15.5 11L16 11"
        const val plus = "M12 5L12 19M5 12L19 12"
        const val code = "M4 6L8.5 6L8.5 11L4 11ZM15.5 6L20 6L20 11L15.5 11ZM4 13.5L8.5 13.5L8.5 18.5L4 18.5ZM9.7 6L14.2 6L14.2 11L9.7 11ZM9.7 13.5L14.2 13.5L14.2 18.5L9.7 18.5ZM15.5 13.5L20 13.5L20 18.5L15.5 18.5Z"
        const val reglages = "M4 7.5L13 7.5M17 7.5L20 7.5M15 5.5L15 9.5M4 16.5L7 16.5M11 16.5L20 16.5M9 14.5L9 18.5"
        const val ok = "M5 12.5L9.5 17L19 7"
        const val non = "M6 6L18 18M18 6L6 18"
        const val suite = "M9.5 5.5L16 12L9.5 18.5"
        const val bas = "M5.5 9.5L12 16L18.5 9.5"
        const val retour = "M14.5 5.5L8 12L14.5 18.5"
        const val fleche = "M5 12L18.5 12M12.5 6L18.5 12L12.5 18"
        const val biais = "M6 18L18 6M9 6L18 6L18 15"
        const val lire = "M8 5.5L8 18.5L18.5 12Z"
        const val scan = "M4 8.5L4 4L8.5 4M15.5 4L20 4L20 8.5M20 15.5L20 20L15.5 20M8.5 20L4 20L4 15.5M7.5 12L16.5 12"
        const val route = "M3 18.5C8 18.5 7 12.5 12 12.5C17 12.5 16 6.5 21 6.5M3 21L21 21"
        const val horloge = "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM12 7.5L12 12L15 14.5"
        const val telecharger = "M12 4L12 15M7 10.5L12 15.5L17 10.5M4.5 20L19.5 20"
        const val corbeille = "M4.5 7L19.5 7M9 7L9 4.5L15 4.5L15 7M6.5 7L7.5 20L16.5 20L17.5 7"
        const val stylet = "M4.5 19.5L5.7 14.8L16 4.5L19.5 8L9.2 18.3ZM13.5 7L17 10.5"
        const val micro = "M9.5 4L14.5 4L14.5 13L9.5 13ZM6 11L6 12C6 15.314 8.686 18 12 18C15.314 18 18 15.314 18 12L18 11M12 18L12 21"
        const val texte = "M4.5 6.5L4.5 5L16.5 5L16.5 6.5M10.5 5L10.5 18M8.5 18L12.5 18M15 12.5L15 11L21 11L21 12.5M18 11L18 18M16.7 18L19.3 18"
        const val cadenas = "M6 11L18 11L18 20L6 20ZM8.5 11L8.5 8C8.5 6.067 10.067 4.5 12 4.5C13.933 4.5 15.5 6.067 15.5 8L15.5 11"
        const val menu = "M4 7.5L20 7.5M4 16.5L20 16.5"
        const val pi = "M4 7L20 7L20 17L4 17ZM8 10L12 10L12 14L8 14ZM15.5 10L17 10M15.5 13.5L17 13.5M7 7L7 5M10 7L10 5M13 7L13 5"
        const val navigateur = "M3 5L21 5L21 19L3 19ZM3 9L21 9M6 7L6.5 7M8.5 7L9 7"
        const val disque = "M4 6L20 6L20 18L4 18ZM7.5 14.5L11.5 14.5M16 14.5L16.5 14.5"
        const val carnet = "M6 4L19 4L19 20L6 20ZM9.5 8.5L15.5 8.5M9.5 12L15.5 12"
        const val etoile = "M12 3.5L14.6 9L20.6 9.8L16.2 14L17.3 20L12 17.1L6.7 20L7.8 14L3.4 9.8L9.4 9Z"
        const val oeil = "M2.5 12C5 7.5 8.3 5.5 12 5.5C15.7 5.5 19 7.5 21.5 12C19 16.5 15.7 18.5 12 18.5C8.3 18.5 5 16.5 2.5 12ZM12 14.8C13.546 14.8 14.8 13.546 14.8 12C14.8 10.454 13.546 9.2 12 9.2C10.454 9.2 9.2 10.454 9.2 12C9.2 13.546 10.454 14.8 12 14.8Z"
        const val oeilnon = "M2.5 12C5 7.8 8.3 6 12 6C15.7 6 19 7.8 21.5 12C19 16.2 15.7 18 12 18C8.3 18 5 16.2 2.5 12ZM5 19L19 5"
        const val clavier = "M2.5 6.5L21.5 6.5L21.5 17.5L2.5 17.5ZM6 10L7.5 10M10 10L11.5 10M14 10L15.5 10M17.5 10L18 10M7.5 14L16.5 14"
        const val curseur = "M6 3.5L18.5 13.5L12 13.5L8.5 19.5Z"
        const val loupe = "M10.5 17C14.09 17 17 14.09 17 10.5C17 6.91 14.09 4 10.5 4C6.91 4 4 6.91 4 10.5C4 14.09 6.91 17 10.5 17ZM15.3 15.3L20.5 20.5"
        const val image = "M3 5L21 5L21 19L3 19ZM3 19L14.5 7.5M14.5 5L14.5 8"
        const val info = "M12 20.5C16.694 20.5 20.5 16.694 20.5 12C20.5 7.306 16.694 3.5 12 3.5C7.306 3.5 3.5 7.306 3.5 12C3.5 16.694 7.306 20.5 12 20.5ZM12 11L12 16.5M12 7.3L12 9"
        const val nuage = "M7 18.5L17.5 18.5C19.337 18.388 20.812 16.944 20.963 15.11C21.113 13.276 19.894 11.61 18.1 11.2C17.754 8.384 15.483 6.195 12.656 5.953C9.829 5.712 7.219 7.483 6.4 10.2C4.347 10.635 2.93 12.519 3.082 14.612C3.233 16.705 4.906 18.365 7 18.5Z"
        const val ecranplus = "M3 5.5L14 5.5L14 14.5L3 14.5ZM5.5 18.5L11.5 18.5M8.5 14.5L8.5 18.5M17 5.5L21 5.5L21 18.5L17 18.5M17 9L21 5.5"
        const val clavier2 = "M2.5 6L21.5 6L21.5 18L2.5 18ZM6 9.5L7 9.5M9.7 9.5L10.7 9.5M13.3 9.5L14.3 9.5M17 9.5L18 9.5M6 12.5L7 12.5M17 12.5L18 12.5M9 15L15 15"
        const val souris2 = "M12 3.5C9.239 3.5 7 5.739 7 8.5L7 15.5C7 18.261 9.239 20.5 12 20.5C14.761 20.5 17 18.261 17 15.5L17 8.5C17 5.739 14.761 3.5 12 3.5ZM12 7L12 10.5"
        const val sticks = "M12 3.5C7.306 3.5 3.5 7.306 3.5 12C3.5 16.694 7.306 20.5 12 20.5C16.694 20.5 20.5 16.694 20.5 12C20.5 7.306 16.694 3.5 12 3.5ZM14.5 7.5C12.843 7.5 11.5 8.843 11.5 10.5C11.5 12.157 12.843 13.5 14.5 13.5C16.157 13.5 17.5 12.157 17.5 10.5C17.5 8.843 16.157 7.5 14.5 7.5Z"
        const val vibre = "M8 6L16 6L16 18L8 18ZM5 9L5 15M2.5 10.5L2.5 13.5M19 9L19 15M21.5 10.5L21.5 13.5"
        const val oeil2 = "M2.5 12C7.5 5 16.5 5 21.5 12C16.5 19 7.5 19 2.5 12ZM12 14.5C13.381 14.5 14.5 13.381 14.5 12C14.5 10.619 13.381 9.5 12 9.5C10.619 9.5 9.5 10.619 9.5 12C9.5 13.381 10.619 14.5 12 14.5Z"
        const val passkey = "M8.5 11C10.433 11 12 9.433 12 7.5C12 5.567 10.433 4 8.5 4C6.567 4 5 5.567 5 7.5C5 9.433 6.567 11 8.5 11ZM3 19.5L3 18.5C3 16.291 4.791 14.5 7 14.5L10 14.5M17 13C18.657 13 20 11.657 20 10C20 8.343 18.657 7 17 7C15.343 7 14 8.343 14 10C14 11.657 15.343 13 17 13ZM17 13L17 20.5M17 16.5L19.5 16.5M17 20L19.5 20"
        const val lettre = "M3 5.5L21 5.5L21 18.5L3 18.5ZM3.5 6L12 13L20.5 6"
        const val chercher = "M10.5 17C14.09 17 17 14.09 17 10.5C17 6.91 14.09 4 10.5 4C6.91 4 4 6.91 4 10.5C4 14.09 6.91 17 10.5 17ZM15.5 15.5L20.5 20.5"
        const val alerte = "M12 4L21 20L3 20ZM12 10L12 15M12 17L12 17.8"
        const val lien = "M10 14C10.752 14.763 11.779 15.193 12.85 15.193C13.921 15.193 14.948 14.763 15.7 14L18.7 11C20.274 9.426 20.274 6.874 18.7 5.3C17.126 3.726 14.574 3.726 13 5.3L12 6.3M14 10C13.248 9.237 12.221 8.807 11.15 8.807C10.079 8.807 9.052 9.237 8.3 10L5.3 13C3.726 14.574 3.726 17.126 5.3 18.7C6.874 20.274 9.426 20.274 11 18.7L12 17.7"
        const val stop = "M6.5 6.5L17.5 6.5L17.5 17.5L6.5 17.5Z"
        const val rec = "M12 18.5C15.59 18.5 18.5 15.59 18.5 12C18.5 8.41 15.59 5.5 12 5.5C8.41 5.5 5.5 8.41 5.5 12C5.5 15.59 8.41 18.5 12 18.5Z"
        const val partage = "M14.5 6.5L8.5 10.5M8.5 13.5L14.5 17.5M17 8C18.381 8 19.5 6.881 19.5 5.5C19.5 4.119 18.381 3 17 3C15.619 3 14.5 4.119 14.5 5.5C14.5 6.881 15.619 8 17 8ZM6 14.5C7.381 14.5 8.5 13.381 8.5 12C8.5 10.619 7.381 9.5 6 9.5C4.619 9.5 3.5 10.619 3.5 12C3.5 13.381 4.619 14.5 6 14.5ZM17 21C18.381 21 19.5 19.881 19.5 18.5C19.5 17.119 18.381 16 17 16C15.619 16 14.5 17.119 14.5 18.5C14.5 19.881 15.619 21 17 21Z"
        const val stats = "M4 20L4 12M9.5 20L9.5 5M15 20L15 11M20 20L20 8"
        const val menuClavier = "M3 6.5L21 6.5L21 17.5L3 17.5ZM6.5 10L7.5 10M10 10L11 10M13.5 10L14.5 10M17 10L17.5 10M7.5 14L16.5 14"
        const val fin = "M12 4L12 12M7.5 6.5C5.246 8.392 4.416 11.491 5.422 14.256C6.429 17.022 9.057 18.862 12 18.862C14.943 18.862 17.571 17.022 18.578 14.256C19.584 11.491 18.754 8.392 16.5 6.5"
        const val grille = "M4 4L10.5 4L10.5 10.5L4 10.5ZM13.5 4L20 4L20 10.5L13.5 10.5ZM4 13.5L10.5 13.5L10.5 20L4 20ZM13.5 13.5L20 13.5L20 20L13.5 20Z"
        const val plein = "M4 9L4 4L9 4M15 4L20 4L20 9M20 15L20 20L15 20M9 20L4 20L4 15"
        const val muet = "M4 9.5L7.5 9.5L12 5.5L12 18.5L7.5 14.5L4 14.5ZM16 9.5L21 14.5M21 9.5L16 14.5"
        const val microno = "M9.5 4L14.5 4L14.5 13L9.5 13ZM6 11L6 12C6 15.314 8.686 18 12 18C15.314 18 18 15.314 18 12L18 11M12 18L12 21M4.5 20L19.5 4"
        const val cam = "M3 7L15 7L15 17L3 17ZM15 10.5L21 7.5L21 16.5L15 13.5"
        const val camno = "M3 7L15 7L15 17L3 17ZM15 10.5L21 7.5L21 16.5L15 13.5M4.5 20.5L18.5 3.5"
        const val commandes = "M6 3.5L18.5 12L13 13L10 18.5Z"
        const val sessionPartage = "M6 14.5C7.381 14.5 8.5 13.381 8.5 12C8.5 10.619 7.381 9.5 6 9.5C4.619 9.5 3.5 10.619 3.5 12C3.5 13.381 4.619 14.5 6 14.5ZM17.5 8.5C18.881 8.5 20 7.381 20 6C20 4.619 18.881 3.5 17.5 3.5C16.119 3.5 15 4.619 15 6C15 7.381 16.119 8.5 17.5 8.5ZM17.5 20.5C18.881 20.5 20 19.381 20 18C20 16.619 18.881 15.5 17.5 15.5C16.119 15.5 15 16.619 15 18C15 19.381 16.119 20.5 17.5 20.5ZM8.2 10.9L15.3 7.2M8.2 13.1L15.3 16.8"
        const val sessionClavier = "M2.5 6L21.5 6L21.5 18L2.5 18ZM6 9.5L7 9.5M9.7 9.5L10.7 9.5M13.3 9.5L14.3 9.5M17 9.5L18 9.5M6 12.5L7 12.5M9.7 12.5L10.7 12.5M13.3 12.5L14.3 12.5M17 12.5L18 12.5M8 15.5L16 15.5"
        const val sessionFin = "M12 3.5L12 11.5M7 6.5C4.682 8.573 3.884 11.861 4.994 14.766C6.103 17.671 8.89 19.59 12 19.59C15.11 19.59 17.897 17.671 19.006 14.766C20.116 11.861 19.318 8.573 17 6.5"
        const val max = "M13 3L5.5 13.5L12 13.5L11 21L18.5 10.5L12 10.5Z"
        const val auto = "M4 20L15 9M17.5 3L17.5 8M15 5.5L20 5.5M19 12L19 15M17.5 13.5L20.5 13.5M9 3.5L9 6.5M7.5 5L10.5 5"
        const val globe = "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM4 12L20 12M12 4C17 9 17 15 12 20M12 4C7 9 7 15 12 20"
        const val sessionStats = "M3 12L7 12L9.5 6L13.5 18L16 12L21 12"
        const val aide = "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM9.8 9.8C9.814 8.666 10.653 7.712 11.775 7.552C12.898 7.392 13.969 8.074 14.3 9.159C14.63 10.243 14.121 11.407 13.1 11.9C12.3 12.3 12 12.9 12 13.7M12 16L12 16.8"
        const val vite = "M4 12L16 12M11 6.5L16.5 12L11 17.5M20 5L20 19"
        const val rond = "M12 17.5C15.038 17.5 17.5 15.038 17.5 12C17.5 8.962 15.038 6.5 12 6.5C8.962 6.5 6.5 8.962 6.5 12C6.5 15.038 8.962 17.5 12 17.5Z"
        const val haut = "M5.5 14.5L12 8L18.5 14.5"
        const val sessionTv = "M3 5L21 5L21 16.5L3 16.5ZM8.5 20L15.5 20"
        const val sessionTablet = "M5 3.5L19 3.5L19 20.5L5 20.5ZM10.5 17.5L13.5 17.5"
        const val sessionPhone = "M7.5 3L16.5 3L16.5 21L7.5 21ZM11 18L13 18"
        const val effacer = "M9 6L21 6L21 18L9 18L3 12ZM12.5 9.5L17.5 14.5M17.5 9.5L12.5 14.5"
        const val envoi = "M4 12L17 12M12 6.5L17.5 12L12 17.5"
    }
}
