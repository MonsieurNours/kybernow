package fr.leslignesclaires.kybernow.session

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.ui.unit.em
import androidx.compose.ui.text.style.TextOverflow
import fr.leslignesclaires.kybernow.ui.WordFit
import androidx.compose.foundation.text.BasicText
import fr.leslignesclaires.kybernow.ui.KnFonts
import fr.leslignesclaires.kybernow.ui.FitTitle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.Layout
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.unit.sp
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import kotlinx.coroutines.delay
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.RouteTransport
import fr.leslignesclaires.kybernow.core.ShareAvailability
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.core.ShortcutReminder
import fr.leslignesclaires.kybernow.core.ShortcutSheet
import fr.leslignesclaires.kybernow.core.ShortcutTexts
import fr.leslignesclaires.kybernow.model.Mic
import fr.leslignesclaires.kybernow.model.KeyboardKeys
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.PenChoice
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.FocusCard
import fr.leslignesclaires.kybernow.ui.GlassButton
import fr.leslignesclaires.kybernow.ui.HdrChip
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.PrimaryButton
import fr.leslignesclaires.kybernow.ui.Title
import fr.leslignesclaires.kybernow.ui.fmt
import fr.leslignesclaires.kybernow.ui.home.motorsLabel
import fr.leslignesclaires.kybernow.ui.home.profileLabel
import fr.leslignesclaires.kybernow.ui.home.profileIcon
import fr.leslignesclaires.kybernow.ui.panel
import fr.leslignesclaires.kybernow.ui.share.QualityChoices
import fr.leslignesclaires.kybernow.ui.share.qualityLabel

/** Ce qu'a donné « Copier le lien ». */
enum class ShareCopy { COPIED, FAILED }

/** Ce que l'interface de session montre et ce qu'elle peut demander. */
class SessionUi(
    /** Le nom de l'ordinateur ; pour un invité, « Invité sur {nom} » (docs/link-ui.md, « Partage »). */
    val hostName: String,
    val tv: Boolean,
    val state: SessionState,
    val actions: SessionActions,
    /** La manette à l'écran (téléphone, tablette) : ses touchers, ce qu'elle envoie, son état pour le dessin. */
    val pad: OnScreenPad = OnScreenPad(PadOut.NONE),
    /** Session d'invité (KyberNow Share) : barre réduite selon son rôle ([SessionState.shareRole]), ni profil ni réglages. */
    val guest: Boolean = false,
    /** Le nom de l'ordinateur tel quel, pour le panneau de partage de l'hôte (« Partager {nom} »). */
    val computerName: String = hostName,
    /**
     * Session d'emprunt (prêt de l'ordinateur, docs/pret.md) : [lender] est le prénom de l'hôte (« Prêté par {hôte} »),
     * [lendUntil] la fin prévue (secondes Unix ; nulle : « Jusqu'à ce que {hôte} reprenne »). Ni profil, ni réglages de
     * l'ordinateur, ni presse-papiers, ni partage.
     */
    val borrower: Boolean = false,
    val lender: String = "",
    val lendUntil: Long? = null,
    /**
     * Partie sur une console PlayStation (docs/link-ui.md, « Consoles PlayStation ») : même écran de connexion, même
     * barre et même menu, avec ce qui a du sens pour une console ; nul pour un ordinateur.
     */
    val console: ConsoleUi? = null,
    /**
     * L'ordinateur est une Station Mac (docs/link-ui.md, « Face à une Station Mac ») : le menu Touches et la rangée du
     * clavier de l'écran proposent les touches du Mac. Toujours faux pour un invité et un ami qui emprunte.
     */
    val mac: Boolean = false,
    /** L'avertissement du prêt, selon le système de la Station (`lend::warning` du cœur). */
    val lendWarningText: String = "",
    /**
     * « Regarder » avec un compte (docs/link-ui.md, « Regarder, barre ») : la session d'un invité ([guest] vrai), avec
     * « Arrêter de regarder » et, quand la Station le permet, « Écran » et sa liste ; nul pour un invité venu par un code.
     */
    val watch: WatchUi? = null,
) {
    var menuOpen by mutableStateOf(false)
    var barOpen by mutableStateOf(false)
    var keyboardOpen by mutableStateOf(false)
    /** Ouvert par l'ordinateur sur un champ de texte (docs/clavier-automatique.md), et les touches de ce champ. */
    var keyboardAuto by mutableStateOf(false)
    var keyboardKeys by mutableStateOf(KeyboardKeys.TEXT)
    var keysOpen by mutableStateOf(false)
    var statsOpen by mutableStateOf(false)
    /**
     * Raccourcis (docs/link-ui.md, « Raccourcis ») : la liste ouverte, telle que le cœur la donne ([shortcuts], nulle
     * fermée) ; l'avis du début de session ([reminder], en bas de l'image, cinq secondes) ; ce qui est branché (un
     * clavier, une manette : l'entrée « Raccourcis » de la barre au toucher n'est là qu'avec l'un ou l'autre) ; les
     * textes du cœur ([shortcutTexts], nuls sans réponse : pas d'entrée).
     */
    var shortcuts by mutableStateOf<ShortcutSheet?>(null)
    var reminder by mutableStateOf<ShortcutReminder?>(null)
    var keyboardPlugged by mutableStateOf(false)
    var padPlugged by mutableStateOf(false)
    var shortcutTexts by mutableStateOf<ShortcutTexts?>(null)
    val shortcutsOpen get() = shortcuts != null
    var typing by mutableStateOf(false)
    var passageDone by mutableStateOf(false)
    /** « Se déconnecter » demandé : on attend la fin de la session. */
    var leaving by mutableStateOf(false)
    var profile by mutableStateOf(Profile.GAME)
    /**
     * « HDR » de la barre et du menu (docs/link-ui.md, section HDR) : la puce telle que le cœur la donne pour cet
     * ordinateur et cet écran ([HdrState.HIDDEN] sur un écran SDR, et toujours pour un invité), et le choix gardé.
     */
    var hdrState by mutableStateOf(HdrState.HIDDEN)
    var hdrChoice by mutableStateOf(true)
    /**
     * « Micro » (docs/link-ui.md, « Micro ») : [micShown] quand l'appareil a un micro (jamais au téléviseur), le choix
     * ([micChoice], retenu pour l'ordinateur ; pour la session chez un invité ou un ami qui emprunte) et ce que dit le cœur.
     */
    var micShown by mutableStateOf(false)
    var micChoice by mutableStateOf(false)
    var mic by mutableStateOf(Mic())
    /**
     * « Stylet » (docs/link-ui.md, « Stylet ») : la tuile telle que le cœur la donne (`PenChoice` : montrée quand un
     * stylet a servi ou que l'appareil en a un, et que l'ordinateur le reçoit ; « Pression » ou « Souris »), relue à
     * l'ouverture de la barre ou du menu et à chaque changement.
     */
    var pen by mutableStateOf(PenChoice())
    /**
     * PyroWave (docs/link-ui.md, « PyroWave ») : choisi à la main pour cet ordinateur ([pyroChosen], hôte seulement),
     * le réseau de l'appareil au début ([pyroLink] : câble ou Wi-Fi ; le relais se lit dans la route), le bandeau du
     * début montré ([pyroBanner]) et déjà passé ([pyroBannerDone]) ; le même bandeau sous le titre « Le réseau sature »
     * ([pyroStrained]) quand le cœur dit que le réseau sature (docs/debit-automatique.md).
     */
    var pyroChosen by mutableStateOf(false)
    var pyroLink by mutableStateOf(PyroWaveLink.CABLE)
    var pyroBanner by mutableStateOf(false)
    var pyroBannerDone by mutableStateOf(false)
    var pyroStrained by mutableStateOf(false)
    /**
     * Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : le test gardé quand la session part en Auto
     * ([autoResult], hôte seulement), le réseau de l'appareil au début ([autoNetwork] : « Wi-Fi », « Ethernet », le nom
     * du Wi-Fi), et le bandeau « Autre réseau que celui du test » ([otherNetwork]) déjà jugé ([otherNetworkDone]).
     */
    var autoResult by mutableStateOf<String?>(null)
    var autoNetwork by mutableStateOf<String?>(null)
    var otherNetwork by mutableStateOf(false)
    var otherNetworkDone by mutableStateOf(false)
    var mouseMode by mutableStateOf(0)
    var directTouch by mutableStateOf(false)
    /** « Ouvrir le clavier tout seul » (réglage de l'ordinateur ; jamais au téléviseur). */
    var autoKeyboard = false
    var remoteMouse by mutableStateOf(false)
    var padMouse by mutableStateOf(false)
    /** Hors téléviseur, la barre ouverte par la combinaison de la manette : la manette la pilote, le jeu ne reçoit rien. */
    var padBar by mutableStateOf(false)
    /** Ce qui ouvre le menu (réglages de l'ordinateur), pour l'aide de l'écran de connexion. */
    var backOpensMenu by mutableStateOf(true)
    var combo by mutableStateOf(true)
    /** Modificateurs collants de la rangée de touches (Ctrl, Alt, ⊞ ; face à un Mac, ⌃, ⌥, ⌘). */
    var sticky by mutableStateOf(emptySet<Int>())
    /** Manette à l'écran affichée (réglage de l'ordinateur, bouton de la barre), sa taille (0 à 2) et son opacité (%). */
    var padShown by mutableStateOf(false)
    var padSize by mutableStateOf(1)
    var padOpacity by mutableStateOf(70)

    // KyberNow Share, côté invité.
    /** La feuille « Qualité de l'image » (les cinq choix, la qualité reçue) est ouverte. */
    var qualityOpen by mutableStateOf(false)
    /** Qui regarde : la feuille « Écran » (les écrans du PC, celui qu'on regarde coché) est ouverte. */
    var watchScreenOpen by mutableStateOf(false)

    // KyberNow Share, côté hôte.
    /** Le panneau du partage (code, lien, QR code, invités) est ouvert. */
    var shareOpen by mutableStateOf(false)
    /** Ce que « Partager » peut faire avec cet ordinateur d'après son info ; nul tant qu'on ne le sait pas (« Partager » reste actif : le toucher le vérifie). */
    var shareAvailability by mutableStateOf<ShareAvailability?>(null)
    /** Pourquoi « Partager » est inactif (le texte du cœur) ; nul s'il est disponible. */
    var shareUnavailable by mutableStateOf<String?>(null)
    /** Un appel d'Admin du partage est en cours. */
    var shareBusy by mutableStateOf(false)
    /** Le dernier refus d'Admin, dans le panneau. */
    var shareError by mutableStateOf<String?>(null)
    /** Le résultat de « Copier le lien » (« Lien copié. » ou « Copie impossible… »), montré un instant. */
    var shareCopy by mutableStateOf<ShareCopy?>(null)

    // Prêt de l'ordinateur, côté ami.
    /** « Rendre l'ordinateur » demande confirmation (« Rendre l'ordinateur à {hôte} ? »). */
    var giveBackConfirm by mutableStateOf(false)
    /** « Revenir » après une fin subie (réseau perdu) : où en est le nouvel emprunt ; nul avant. */
    var comeBack by mutableStateOf<ComeBack?>(null)

    // Prêt de l'ordinateur, côté hôte.
    /** Le panneau « Prêter {nom} » (durée, compte Steam, code, demandes) est ouvert. */
    var lendOpen by mutableStateOf(false)
    /** Ce que « Prêter l'ordinateur… » peut faire, d'après l'info de l'ordinateur ; nul tant qu'on ne le sait pas. */
    var lendAvailable by mutableStateOf<LendAvailable?>(null)
    /** Un appel d'Admin du prêt est en cours. */
    var lendBusy by mutableStateOf(false)
    /** Le dernier refus d'Admin, dans le panneau du prêt. */
    var lendError by mutableStateOf<String?>(null)
    /** Le résultat de « Copier le lien » du code de prêt. */
    var lendCopy by mutableStateOf<ShareCopy?>(null)
    /** La durée et le compte Steam choisis pour le prochain code (proposés : 2 heures, son compte Steam). */
    var lendDuration by mutableStateOf(LendDuration.DEFAULT)
    var lendSteam by mutableStateOf(LendSteam.FRIEND)
    /** L'avertissement (« Votre ami joue dans votre session Windows… ») : montré tant qu'aucun code n'a été créé sur cet appareil. */
    var lendWarning by mutableStateOf(true)

    /** « Prêter l'ordinateur… » est possible : l'ordinateur le permet, ou on ne sait pas encore. */
    val lendUsable get() = lendAvailable.let { it == null || it == LendAvailable.ON }

    /** « Partager » est actif : l'ordinateur le permet, ou on ne sait pas encore (le toucher le vérifie). */
    val shareUsable get() = shareAvailability.let { it == null || it == ShareAvailability.AVAILABLE }

    /** Un invité n'a ni le clavier ni la souris à moins que son rôle les donne ; l'hôte, toujours. */
    fun keyboardMouseAllowed(role: ShareRole = state.shareRole.value) = !guest || role.keyboardMouse

    /** Un menu, une feuille, la barre, le clavier… par-dessus l'image (la manette à part). */
    val covering get() = leaving || !passageDone || menuOpen || barOpen || keyboardOpen || statsOpen || typing || shareOpen || qualityOpen || watchScreenOpen || lendOpen || giveBackConfirm || shortcutsOpen

    /** Quelque chose est à l'écran par-dessus l'image (l'avis des raccourcis compris, qui ne prend rien). */
    val anything get() = passageDone && !leaving && (covering || padShown || reminder != null)

    /** La session s'arrête : plus un menu ni une feuille. */
    fun closeAll() {
        menuOpen = false; barOpen = false; keysOpen = false; keyboardOpen = false; typing = false; shareOpen = false; qualityOpen = false
        watchScreenOpen = false; lendOpen = false; giveBackConfirm = false; statsOpen = false; shortcuts = null; reminder = null
    }
}

/**
 * « Regarder » (droit « Regarder » d'un compte) : les mots du cœur, [stop] « Arrêter de regarder » (à la place de
 * « Quitter le partage ») et [screen] « Écran », et les écrans du PC pour ce menu ([screens] : `id` et « Écran 1 —
 * 3840 × 2160 », le principal d'abord ; vide quand l'écran ne se change pas ou qu'il n'y en a qu'un).
 */
data class WatchUi(val stop: String, val screen: String, val screens: List<Pair<Int, String>> = emptyList())

interface SessionActions {
    fun resume()
    fun quit()
    fun setProfile(p: Profile)
    /** « HDR » coché ou non en session : gardé pour cet ordinateur, l'image est relancée. */
    fun setHdr(on: Boolean) {}
    /** « Micro » allumé ou coupé (barre, raccourci V) ; refusé par l'ordinateur : la raison en avis. */
    fun setMicrophone(on: Boolean) {}
    /** « Stylet » : bascule entre « Pression » et « Souris » (tuile, raccourci P) ; retenu pour l'ordinateur. */
    fun togglePen() {}
    /** « Passer en HEVC » du bandeau PyroWave : l'image repart en HEVC, pour cette session seulement. */
    fun switchToHevc() {}
    /** « Refaire le test » du profil Auto : le panneau du test s'ouvre après la session. */
    fun retestAuto() {}
    fun setMouseMode(m: Int)
    fun setDirectTouch(on: Boolean)
    fun setRemoteMouse(on: Boolean)
    fun setPadMouse(on: Boolean)
    /** « Raccourcis » (barre, tuile) : la liste des raccourcis de cette session. */
    fun openShortcuts() {}
    fun shortcut(s: Shortcut)
    fun key(scancode: Int)
    fun text(s: String)
    fun restoreMode()
    fun pickDisplay(id: Int)
    fun openKeyboard(open: Boolean)
    /** « ABC » sur le pavé du code PIN. */
    fun keyboardLetters() {}
    /** Affiche ou retire la manette à l'écran (retenu pour l'ordinateur). */
    fun setOnScreenPad(on: Boolean)
    /** Disposition de la manette à l'écran : « Simple » ou « Complète » (retenue pour l'ordinateur). */
    fun setPadLayout(simple: Boolean)

    // KyberNow Share, côté invité (docs/link-ui.md, « Partage », « Qualité de l'image »).
    /** La « Qualité de l'image » choisie : dite à la Station, qui relance l'image de l'invité seulement ; retenue pour la fois suivante. */
    fun setShareQuality(quality: ShareQuality)

    // Caméra de l'appareil (docs/link-ui.md, « Caméra de l'appareil »).
    /** « Allumer la caméra » / « Éteindre la caméra ». */
    fun toggleCamera() {}
    /** Une caméra de la liste (« Caméra avant », « Caméra arrière ») : gardée, prise tout de suite si elle est allumée. */
    fun pickCamera(id: String) {}
    /** Les caméras de l'appareil (identifiant, libellé) et celle choisie. */
    fun cameras(): List<Pair<String, String>> = emptyList()
    fun currentCamera(): String? = null
    /** La ligne « Caméra » des statistiques ; nulle éteinte. */
    fun cameraStatsLine(): String? = null
    /** « Essai » d'un APK d'essai : le réglage suivant ([PadTrial]). */
    fun nextTrial() {}
    /** Qui regarde : « Écran » choisi (un `id` de [WatchUi.screens]) ; l'image repart sur cet écran. */
    fun watchScreen(id: Int) {}

    // KyberNow Share, côté hôte (docs/link-ui.md, « Partage »).
    /** « Partager » : ouvre le partage de l'écran principal (ou montre celui qui est ouvert) et son panneau. */
    fun share()
    /** « Nouveau code » : les invités déjà là restent. */
    fun shareNewCode()
    /** « Laisser les invités parler » (docs/micro.md) : leur micro arrive sur l'ordinateur, tout de suite pour ceux déjà là. */
    fun shareSetSpeak(on: Boolean) {}
    /** « Donner les manettes » (`on`) ou « Reprendre les manettes » : le clavier et la souris de l'invité ne changent pas. */
    fun shareSetPads(guest: ShareGuest, on: Boolean)
    /** « Donner le clavier et la souris » (`on`) ou « Reprendre le clavier et la souris » : ses manettes ne changent pas. */
    fun shareSetKeyboardMouse(guest: ShareGuest, on: Boolean)
    /** « Accepter » la demande d'un invité venu par le relais (`pending`) : il entre dans le partage, spectateur. */
    fun shareAccept(guest: ShareGuest)
    /** « Refuser » la demande d'un invité venu par le relais. */
    fun shareRefuse(guest: ShareGuest)
    /** « Retirer » un invité. */
    fun shareRemove(guest: ShareGuest)
    /** « Arrêter le partage » : tout le monde sort. */
    fun shareStop()
    /** « Copier le lien ». */
    fun shareCopyLink()

    // Prêt de l'ordinateur, côté ami (docs/link-ui.md, « Prêt de l'ordinateur ») : rien à faire hors d'un emprunt.
    /** « Rendre l'ordinateur », après la confirmation : la session finit, l'ordinateur revient à l'hôte. */
    fun giveBack() {}
    /** « Revenir » (pendant 15 min après une fin subie) : la même demande d'emprunt, puis une nouvelle session. */
    fun comeBack() {}
    /** « Annuler » l'attente de l'hôte pendant « Revenir ». */
    fun comeBackCancel() {}

    // Prêt de l'ordinateur, côté hôte.
    /** « Prêter l'ordinateur… » : ouvre le panneau (et relit la vue du prêt). */
    fun lend() {}
    /** « Créer un code » avec la durée et le compte Steam choisis. */
    fun lendCreateCode() {}
    /** « Annuler le code ». */
    fun lendCancelCode() {}
    /** « Accepter » ou « Refuser » une demande d'emprunt. */
    fun lendAnswer(request: LendRequest, accept: Boolean) {}
    /** « Copier le lien » du code de prêt. */
    fun lendCopyLink() {}

    // Enregistrement de la session, côté hôte (docs/link-ui.md, « Enregistrement de la session »).
    /** « Enregistrer » ou « Arrêter l'enregistrement » ; coupé dans Admin : la raison en avis. */
    fun record() {}
}

/** « Revenir » : l'emprunt refait ([WORKING], « Préparation de l'ordinateur »), l'attente de l'hôte, ou un refus ([message]). */
data class ComeBack(val step: Step, val message: String? = null) {
    enum class Step { WORKING, WAITING, FAILED }
}

@Composable
fun SessionOverlay(ui: SessionUi) {
    val ended by ui.state.ended.collectAsState()
    val role by ui.state.shareRole.collectAsState()
    // Le bas de la barre (téléphone, tablette) et des avis : la barre peut prendre deux lignes ou plus, les avis passent
    // dessous ; au téléviseur, le menu commence sous les avis, dont les boutons restent à la télécommande.
    var barBottom by remember { mutableIntStateOf(0) }
    var capsulesBottom by remember { mutableIntStateOf(0) }
    var height by remember { mutableIntStateOf(0) }
    Box(Modifier.fillMaxSize().onSizeChanged { height = it.height }) {
        // Sous la liste des raccourcis ouverte, rien ne s'atteint (lecteur d'écran compris) : elle garde la main.
        Box(Modifier.fillMaxSize().then(if (ui.shortcutsOpen) Modifier.clearAndSetSemantics { } else Modifier)) {
        // La manette sous tout le reste : la barre, la rangée du clavier et les feuilles gardent leurs touchers.
        // Un invité sans les manettes n'en a pas : rien de ce qu'il toucherait ne partirait.
        if (!ui.tv && ui.padShown && (!ui.guest || role.pads) && ui.passageDone && !ui.leaving && ended?.error == null) OnScreenPadLayer(ui)
        Capsules(ui, if (ui.barOpen) barBottom else 0, Modifier.align(Alignment.TopCenter).onSizeChanged { capsulesBottom = it.height })
        // Barre fermée (téléphone, tablette : pas de barre permanente) : la petite icône du micro tant qu'il est envoyé.
        if (!ui.tv && !ui.barOpen && ui.passageDone && !ui.leaving && ui.mic.sent) MicIndicator(ui, Modifier.align(Alignment.TopEnd))
        CameraIndicator(ui, Modifier.align(Alignment.TopStart))
        if (!ui.passageDone) Passage(ui)
        if (ui.tv) {
            // Sous les avis et leurs boutons, que son voile ne couvre pas (pendant la connexion, au-dessus de l'écran de connexion).
            AnimatedVisibility(ui.menuOpen, Modifier.zIndex(if (ui.passageDone) -1f else 0f), enter = fadeIn(tween(160)), exit = fadeOut(tween(160))) { TvMenu(ui, capsulesBottom) }
        } else {
            // Rien sur l'image tant que la barre est fermée : elle s'ouvre par le geste Retour.
            AnimatedVisibility(ui.barOpen, Modifier.align(Alignment.TopCenter), enter = slideInVertically { -it } + fadeIn(), exit = slideOutVertically { -it } + fadeOut()) {
                PhoneBar(ui, Modifier.onSizeChanged { barBottom = it.height })
            }
            if (ui.keyboardOpen) KeyRow(ui, Modifier.align(Alignment.BottomCenter).imePadding())
        }
        if (ui.statsOpen) {
            // Sous la barre tant qu'il y reste de quoi les lire (elles défilent) ; sinon par-dessus.
            val under = with(LocalDensity.current) { if (ui.barOpen && height - barBottom >= 200.dp.roundToPx()) barBottom.toDp() else 0.dp }
            Stats(ui, Modifier.align(if (ui.tv) Alignment.TopEnd else Alignment.BottomEnd).padding(top = under).padding(LocalScale.current.dp(20f)))
        }
        if (ui.keysOpen) KeysSheet(ui, Modifier.align(Alignment.Center))
        if (ui.qualityOpen && ui.guest) QualitySheet(ui, Modifier.align(Alignment.Center))
        if (ui.watchScreenOpen && ui.watch != null) WatchScreenSheet(ui, ui.watch, Modifier.align(Alignment.Center))
        if (ui.typing) TypeText(ui, Modifier.align(Alignment.Center))
        if (ui.shareOpen) SharePanel(ui, Modifier.align(Alignment.Center))
        if (ui.lendOpen && !ui.guest && !ui.borrower) LendPanel(ui, Modifier.align(Alignment.Center))
        if (ui.giveBackConfirm && ui.borrower) GiveBackConfirm(ui, Modifier.align(Alignment.Center))
        ui.console?.let { c ->
            if (ui.passageDone && ended == null) ConsoleCantDisplay(c, Modifier.align(Alignment.Center))
            if (ended == null) ConsoleKeyboard(c, !ui.tv, Modifier.align(Alignment.BottomCenter).imePadding())
        }
        // L'avis du début de session, en bas de l'image ; il s'efface sous un menu, le clavier de l'écran ou la liste.
        ui.reminder?.takeIf { !ui.menuOpen && !ui.keyboardOpen && !ui.shortcutsOpen && ui.console?.keyboard == null && ended == null }?.let {
            ShortcutsReminderCapsule(it, Modifier.align(Alignment.BottomCenter))
        }
        }
        // La liste des raccourcis, par-dessus tout (la barre, le menu, une feuille) : elle garde le clavier et la manette.
        ui.shortcuts?.takeIf { ended == null }?.let { ShortcutsSheet(it, { ui.shortcuts = null }) }
        ended?.takeIf { it.error != null }?.let { EndedCard(ui, it, Modifier.align(Alignment.Center)) }
        // Un invité et l'ami qui emprunte ne changent rien à l'ordinateur : pas de remise en place à attendre.
        AnimatedVisibility(ui.leaving, enter = fadeIn(tween(220)), exit = fadeOut(tween(160))) { Leaving(ui.guest || ui.borrower || ui.console != null) }
    }
}

/**
 * Pendant la fin de session : l'image s'efface, l'ordinateur se remet (un invité ne change rien à
 * l'ordinateur : pas de remise en place à attendre).
 */
@Composable
private fun Leaving(guest: Boolean) {
    val s = LocalScale.current
    Box(Modifier.fillMaxSize().background(Kn.ink.copy(alpha = 0.9f)), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
            androidx.compose.material3.CircularProgressIndicator(Modifier.size(s.dp(36f)), color = Kn.spectre, strokeWidth = s.dp(3f))
            Body(stringResource(R.string.session_leaving), size = 20f, weight = 600)
            if (!guest) Body(stringResource(R.string.session_leaving_detail), size = 14f, color = Kn.muted)
        }
    }
}

// MARK: - Passage

/**
 * L'écran de connexion : l'accueil se coupe le long de la couture à 45°, le tube néon s'allume ;
 * le nom de l'ordinateur et les trois étapes (docs/link-ui.md), ou « La Station redémarre… »
 * quand le cœur la redémarre en dernier recours, comment ouvrir le menu, Annuler.
 * À la première image, les deux moitiés s'écartent sur l'image seule.
 */
@Composable
private fun Passage(ui: SessionUi) {
    val s = LocalScale.current
    val phase by ui.state.phase.collectAsState()
    val ended by ui.state.ended.collectAsState()
    val restarting by ui.state.stationRestarting.collectAsState()
    val open = remember { Animatable(0f) }
    val neon = remember { Animatable(0f) }
    LaunchedEffect(Unit) { neon.animateTo(1f, tween(900)) }
    LaunchedEffect(phase) {
        if (phase == Phase.STREAMING) {
            open.animateTo(1f, tween(900, easing = FastOutSlowInEasing))
            ui.passageDone = true
        }
    }
    Box(Modifier.fillMaxSize()) {
        Canvas(Modifier.fillMaxSize()) {
            val w = size.width
            val h = size.height
            val d = (w + h) * 0.6f * open.value
            // Moitié haute-gauche (l'ordinateur) et basse-droite (vous), le long de la couture.
            val top = Path().apply { moveTo(0f, 0f); lineTo(w, 0f); lineTo(0f, h); close() }
            val bottom = Path().apply { moveTo(w, 0f); lineTo(w, h); lineTo(0f, h); close() }
            translate(left = -d * 0.7f, top = -d * 0.7f) { drawPath(top, Kn.ink) }
            translate(left = d * 0.7f, top = d * 0.7f) { drawPath(bottom, Kn.ink2) }
            val a = neon.value * (1f - open.value)
            if (a > 0f) {
                for (i in 4 downTo 1) drawLine(Kn.spectreFlat.copy(alpha = 0.12f * a), Offset(0f, h), Offset(w, 0f), strokeWidth = i * 9.dp.toPx(), cap = StrokeCap.Round)
                drawLine(Kn.spectre.copy(alpha = a), Offset(0f, h), Offset(w, 0f), strokeWidth = 3.dp.toPx(), cap = StrokeCap.Round)
                drawLine(Kn.neonCore.copy(alpha = a), Offset(0f, h), Offset(w, 0f), strokeWidth = 1.dp.toPx(), cap = StrokeCap.Round)
            }
        }
        // Un échec laisse sa carte seule (EndedCard).
        if (open.value < 0.5f && ended == null) {
            // Une console : « Connexion à la console », puis « Premières images ».
            val woke = if (ui.console?.woken == true) 1 else 0
            val step = if (ui.console != null) woke + when (phase) {
                Phase.PREPARING, Phase.CONNECTING -> 0
                Phase.FIRST_IMAGES -> 1
                else -> 2
            } else when (phase) {
                Phase.PREPARING -> 0
                Phase.CONNECTING -> 1
                Phase.FIRST_IMAGES -> 2
                else -> 3
            }
            Column(
                Modifier.align(Alignment.BottomCenter).padding(bottom = s.dp(if (ui.tv) 56f else 24f)).padding(horizontal = s.dp(20f))
                    .panel(22.dp).verticalScroll(rememberScrollState()).padding(horizontal = s.dp(26f), vertical = s.dp(18f)).widthIn(min = s.dp(280f), max = s.dp(520f)),
                verticalArrangement = Arrangement.spacedBy(s.dp(8f)),
            ) {
                FitTitle(ui.hostName, size = if (ui.tv) 30f else 22f, min = 12f)
                Spacer(Modifier.height(s.dp(2f)))
                // La Station redémarre (dernier recours) : à la place des étapes, qui reprennent ensuite.
                if (restarting) StepLine(stringResource(R.string.station_restarting), done = false, current = true)
                // L'emprunt : « Préparation de l'ordinateur » en première étape (le mode console de la Station).
                else (if (ui.console != null) listOfNotNull(R.string.ps_step_wake.takeIf { ui.console.woken }, R.string.ps_step_connect, R.string.session_first_images) else listOf(if (ui.borrower) R.string.lend_preparing else R.string.session_preparing, R.string.session_connecting, R.string.session_first_images)).forEachIndexed { i, label ->
                    StepLine(stringResource(label), done = i < step, current = i == step)
                }
                hint(ui)?.let { Body(it, size = 13f, color = Kn.muted, modifier = Modifier.padding(top = s.dp(4f))) }
                Spacer(Modifier.height(s.dp(2f)))
                GlassButton(stringResource(R.string.cancel), { ui.actions.quit() })
            }
        }
    }
}

/** Une étape : faite (coche), en cours (point qui bat), à venir (cercle). */
@Composable
private fun StepLine(label: String, done: Boolean, current: Boolean) {
    val s = LocalScale.current
    val a = if (current && LocalMotion.current) {
        val pulse = rememberInfiniteTransition(label = "étape")
        pulse.animateFloat(1f, 0.35f, infiniteRepeatable(tween(700), RepeatMode.Reverse), label = "battement").value
    } else 1f
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(s.dp(16f)), contentAlignment = Alignment.Center) {
            when {
                done -> KnIcon(KnIcons.check, tint = Kn.spectre, size = 16f)
                current -> Box(Modifier.size(s.dp(8f)).alpha(a).clip(CircleShape).background(Kn.neonCore))
                else -> Box(Modifier.size(s.dp(8f)).clip(CircleShape).border(1.dp, Kn.muted, CircleShape))
            }
        }
        Spacer(Modifier.width(s.dp(12f)))
        Body(label, size = 15f, color = if (done || current) Kn.frost else Kn.muted, weight = if (current) 600 else 400)
    }
}

/** Comment ouvrir le menu ou la barre, d'après les réglages de l'ordinateur ; nul s'il n'y a rien à dire. */
@Composable
private fun hint(ui: SessionUi): String? {
    val role by ui.state.shareRole.collectAsState()
    // Un invité sans les manettes ne forme pas la combinaison de la manette (le cœur ne reçoit pas ses touches) : Retour ouvre le menu, la combinaison non.
    val combo = ui.combo && !(ui.guest && !role.pads)
    return when {
        !ui.tv -> stringResource(R.string.session_hint_touch)
        ui.console != null -> stringResource(R.string.ps_hint_tv)
        ui.backOpensMenu && combo -> stringResource(R.string.session_hint_tv_both)
        ui.backOpensMenu -> stringResource(R.string.session_hint_tv_back)
        combo -> stringResource(R.string.session_hint_combo)
        else -> null
    }
}

// MARK: - Capsules

@Composable
private fun Capsules(ui: SessionUi, barBottom: Int, modifier: Modifier) {
    val s = LocalScale.current
    // Sous la barre, aussi haute qu'elle soit ; à l'étroit (petit téléphone couché), les avis défilent.
    val top = with(LocalDensity.current) { maxOf(s.dp(14f), barBottom.toDp()) }
    val menu = ui.barOpen || ui.menuOpen
    val c by ui.state.capsule.collectAsState()
    val restore by ui.state.restoreOffer.collectAsState()
    Column(modifier.then(if (menu) Modifier.verticalScroll(rememberScrollState()) else Modifier).padding(top = top), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
        // L'enregistrement en cours : la pastille rouge, toujours là, au-dessus des avis.
        RecordingPill(ui)
        // La définition ramenée est déjà dans le bandeau PyroWave du début quand il est là.
        c?.takeUnless { it is Capsule.ResolutionLowered && ui.pyroBanner }?.let { capsule ->
            // La demande d'un invité se choisit : elle ouvre le panneau du partage (docs/link-ui.md, « Partage ») ; celle d'un
            // ami qui veut emprunter l'ordinateur, le panneau du prêt.
            val open = when (capsule) {
                is Capsule.ShareRequest -> Modifier.clip(RoundedCornerShape(999.dp)).clickable { ui.actions.share() }
                is Capsule.LendRequest -> Modifier.clip(RoundedCornerShape(999.dp)).clickable { ui.actions.lend() }
                else -> Modifier
            }
            Row(
                Modifier.panel(999.dp).then(open).padding(horizontal = s.dp(16f), vertical = s.dp(9f)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (capsule is Capsule.Reconnecting) {
                    Box(Modifier.size(s.dp(8f)).clip(CircleShape).background(Kn.spectre))
                    Spacer(Modifier.width(s.dp(10f)))
                }
                if (capsule is Capsule.PadsUnavailable) {
                    KnIcon(KnIcons.gamepad, tint = Kn.frost2, size = 16f)
                    Spacer(Modifier.width(s.dp(8f)))
                }
                Body(capsuleText(capsule), Modifier.weight(1f, fill = false), size = 14f)
                if (capsule is Capsule.Reconnecting) {
                    Spacer(Modifier.width(s.dp(12f)))
                    GlassButton(leaveLabel(ui), { ui.actions.quit() }, singleLine = true)
                }
            }
        }
        PyroBanner(ui)
        OtherNetworkBanner(ui)
        // Au téléphone et à la tablette, « Remettre 2560 × 1440 » est dans la barre.
        if (ui.menuOpen) restore?.let { (w, h) ->
            GlassButton(stringResource(R.string.session_restore, w, h), { ui.actions.restoreMode() }, singleLine = true)
        }
    }
}

@Composable
private fun capsuleText(c: Capsule): String = when (c) {
    is Capsule.Reconnecting -> stringResource(R.string.capsule_reconnecting, c.attempt, c.max)
    Capsule.Relaunched -> stringResource(R.string.capsule_relaunched)
    is Capsule.ModeChanged -> stringResource(if (c.back) R.string.capsule_mode_back else R.string.capsule_mode_changed, c.width, c.height)
    is Capsule.Fallback -> if (c.level >= 2) stringResource(R.string.capsule_fallback_420) else stringResource(R.string.capsule_fallback_bitrate, c.mbps)
    is Capsule.Adapting -> stringResource(R.string.capsule_adapting, c.width, c.height)
    is Capsule.AdaptFailed -> stringResource(R.string.capsule_adapt_failed)
    is Capsule.GamepadConnected -> stringResource(R.string.capsule_gamepad, c.name, c.slot + 1, motorsLabel(c.motors))
    is Capsule.ShareRights -> stringResource(c.text)
    // L'avis de la Station sur l'image de l'invité (« Image allégée pour suivre. ») : le texte du cœur, tel quel.
    is Capsule.ShareNotice -> c.text
    is Capsule.CameraNotice -> c.text
    // Hôte : une demande venue par le relais, avis bref « {prénom} demande à rejoindre. » (le choisir ouvre le panneau).
    is Capsule.ShareRequest -> stringResource(R.string.share_request_notice, c.name)
    // Emprunt : le préavis de 2 min, tel que le cœur l'écrit.
    is Capsule.LendNotice -> c.text
    // Hôte : « Léa veut emprunter l'ordinateur. » (la choisir ouvre le panneau du prêt).
    is Capsule.LendRequest -> stringResource(if (c.slot) R.string.lend_slot_start else R.string.lend_request_wants, c.name)
    is Capsule.LendHostNotice -> c.text
    Capsule.PadsUnavailable -> stringResource(R.string.capsule_pads_unavailable)
    is Capsule.HdrRefused -> c.text.ifBlank { stringResource(R.string.hdr_refused) }
    is Capsule.ResolutionLowered -> c.text
    Capsule.AutoTestLater -> stringResource(R.string.autotest_later)
    is Capsule.RecordingNotice -> c.text
    is Capsule.MicNotice -> c.text
    is Capsule.PyroWaveFallback -> c.text
    is Capsule.DecoderFallback -> c.text
    is Capsule.PenNotice -> c.text
    Capsule.MicNoAccess -> stringResource(R.string.mic_no_access)
}

// MARK: - Téléphone et tablette

/** Ce que les réglages de la barre gardent au moins de large ; en dessous, la barre passe à la ligne. */
private val barSettingsMin = 160.dp

/**
 * Les trois parties de la barre : les réglages, qui défilent ; les pastilles, « Partager », « Prêter l'ordinateur… » et
 * « Enregistrer », toujours visibles ; « Se déconnecter » et la croix. Sur une ligne tant que les réglages y gardent
 * [barSettingsMin] ; sinon les parties passent à la ligne (docs/link-ui.md, « Principes » : la rangée, jamais un
 * libellé) : rien n'est écrasé ni poussé hors de l'écran, quel que soit ce qui s'affiche à la fois.
 */
@Composable
private fun BarParts(settings: @Composable () -> Unit, chips: @Composable () -> Unit, leave: @Composable () -> Unit) {
    val gap = LocalScale.current.dp(6f)
    Layout(contents = listOf(settings, chips, leave)) { (settingsParts, chipsParts, leaveParts), constraints ->
        val set = settingsParts.first()
        val chip = chipsParts.first()
        val quit = leaveParts.first()
        val g = gap.roundToPx()
        val w = constraints.maxWidth
        val leaveWidth = quit.maxIntrinsicWidth(Constraints.Infinity)
        val chipsWidth = chip.maxIntrinsicWidth(Constraints.Infinity).let { if (it > 0) it + g else 0 }
        val setMin = minOf(set.maxIntrinsicWidth(Constraints.Infinity), (barSettingsMin * fontScale.coerceAtLeast(1f)).roundToPx())
        val oneLine = setMin + g + chipsWidth + leaveWidth <= w
        val leaveFirst = setMin + g + leaveWidth <= w
        val l = quit.measure(Constraints(maxWidth = w))
        val st = set.measure(Constraints(maxWidth = if (oneLine) w - g - chipsWidth - leaveWidth else if (leaveFirst) w - g - leaveWidth else w))
        if (oneLine) {
            val c = chip.measure(Constraints(maxWidth = w, maxHeight = constraints.maxHeight))
            val h = maxOf(st.height, c.height, l.height)
            layout(st.width + g + chipsWidth + l.width, h) {
                st.placeRelative(0, (h - st.height) / 2)
                c.placeRelative(st.width + g, (h - c.height) / 2)
                l.placeRelative(st.width + g + chipsWidth, (h - l.height) / 2)
            }
        } else {
            val first = if (leaveFirst) maxOf(st.height, l.height) else st.height
            val last = if (leaveFirst) 0 else l.height + g
            val c = chip.measure(Constraints(maxWidth = w, maxHeight = if (constraints.hasBoundedHeight) (constraints.maxHeight - first - g - last).coerceAtLeast(0) else Constraints.Infinity))
            val second = if (c.height > 0) first + g + c.height else first
            layout(w, second + last) {
                st.placeRelative(0, (first - st.height) / 2)
                c.placeRelative(0, first + g)
                l.placeRelative(w - l.width, if (leaveFirst) (first - l.height) / 2 else second + g)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PhoneBar(ui: SessionUi, modifier: Modifier = Modifier) {
    val s = LocalScale.current
    val sec by ui.state.second.collectAsState()
    val role by ui.state.shareRole.collectAsState()
    val first = remember { FocusRequester() }
    // Ouverte à la manette : le focus sur le premier élément, et de nouveau quand la feuille des
    // touches se ferme. Une image d'attente : la vue d'interface vient de passer de GONE à visible.
    LaunchedEffect(ui.padBar, ui.keysOpen, ui.shareOpen, ui.qualityOpen, ui.watchScreenOpen, ui.lendOpen, ui.giveBackConfirm, ui.shortcutsOpen) {
        if (ui.padBar && !ui.keysOpen && !ui.shareOpen && !ui.qualityOpen && !ui.watchScreenOpen && !ui.lendOpen && !ui.giveBackConfirm && !ui.shortcutsOpen) {
            withFrameNanos { }
            runCatching { first.requestFocus() }
        }
    }
    // Petit téléphone en paysage : « Partager » n'a plus que son icône, pour laisser de la place aux réglages qui défilent.
    BoxWithConstraints(modifier) {
        val compact = maxWidth < 700.dp
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            // Les réglages défilent ; « Partager » et sa pastille, « Se déconnecter » et la croix restent toujours visibles, à droite.
            Box(Modifier.weight(1f, fill = false).padding(s.dp(10f)).panel(16.dp).padding(s.dp(8f))) {
                BarParts(
                    settings = {
                        Row(
                            Modifier.horizontalScroll(rememberScrollState()),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(s.dp(6f)),
                        ) {
                            when {
                                ui.console != null -> ConsoleBarItems(ui, ui.console, first)
                                ui.guest -> GuestBarItems(ui, sec, role, first)
                                ui.borrower -> BorrowerBarItems(ui, sec, first)
                                else -> HostBarItems(ui, sec, first)
                            }
                        }
                    },
                    chips = {
                        // Petit téléphone couché, très grands textes : si elles ne tiennent pas en hauteur, elles défilent.
                        Box(Modifier.verticalScroll(rememberScrollState())) {
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(s.dp(6f)), verticalArrangement = Arrangement.spacedBy(s.dp(6f)),
                                itemVerticalAlignment = Alignment.CenterVertically,
                            ) {
                                // Par le relais (hors de chez vous) : la puce, dans la partie fixe comme « Partager ».
                                RouteChip(ui)
                                // PyroWave en Wi-Fi ou par le relais : la puce ambre, à côté.
                                PyroChip(ui)
                                // Un invité n'a rien à partager ; l'ami qui emprunte a « Prêté par {hôte} », le temps et « Rendre l'ordinateur ».
                                if (ui.borrower) LentItems(ui)
                                else if (!ui.guest && ui.console == null) {
                                    ShareItems(ui, compact)
                                    LendItems(ui)
                                    // « Enregistrer » (Station qui enregistre), après « Prêter l'ordinateur… ».
                                    RecordingItems(ui)
                                }
                                // L'ordinateur a changé de définition : « Remettre 2560 × 1440 ».
                                val restore by ui.state.restoreOffer.collectAsState()
                                restore?.let { (w, h) -> GlassButton(stringResource(R.string.session_restore, w, h), { ui.actions.restoreMode() }, singleLine = true) }
                            }
                        }
                    },
                    leave = {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(s.dp(6f))) {
                            // Un invité quitte le partage : l'ordinateur, lui, ne change pas. L'ami qui emprunte se déconnecte sans rendre
                            // l'ordinateur (il peut revenir pendant 15 min).
                            Box(Modifier.weight(1f, fill = false)) { GlassButton(leaveLabel(ui), { ui.actions.quit() }, singleLine = true) }
                            BarIcon(KnIcons.close, stringResource(R.string.session_close)) { ui.barOpen = false }
                        }
                    },
                )
            }
            if (ui.padBar) Body(stringResource(if (ui.console != null) R.string.ps_pad_bar else R.string.session_pad_bar), Modifier.panel(999.dp).padding(horizontal = s.dp(14f), vertical = s.dp(6f)), size = 12f, color = Kn.frost2)
        }
    }
}

/**
 * Les mesures en direct (latence, images par seconde, débit) ; un toucher ouvre leur panneau. Ce qui ne touche
 * que l'appareil : un invité l'a aussi.
 */
@Composable
internal fun StatsCard(ui: SessionUi, sec: Second?, modifier: Modifier) {
    val s = LocalScale.current
    val statsLabel = stringResource(R.string.session_stats)
    FocusCard({ ui.statsOpen = !ui.statsOpen }, modifier.semantics { contentDescription = statsLabel }) {
        Column(Modifier.padding(horizontal = s.dp(8f))) {
            Mono(sec?.latencyMs?.let { fmt("%.1f ms", it) } ?: "—", size = 14f, color = Kn.frost, weight = 500)
            Mono(stringResource(R.string.session_fps, sec?.fps ?: 0) + " · " + fmt("%.0f Mbit/s", sec?.mbps ?: 0.0), size = 9f)
        }
    }
}

/** La barre de l'hôte (ordinateur ajouté à l'appareil) : mesures, profils, toucher, manette, souris, écran, clavier, touches. */
@Composable
private fun HostBarItems(ui: SessionUi, sec: Second?, first: FocusRequester) {
    StatsCard(ui, sec, Modifier.focusRequester(first))
    Profile.entries.forEach { p -> GlassButton(profileLabel(p), { ui.actions.setProfile(p) }, selected = ui.profile == p, leading = profileIcon(p)) }
    // « HDR », cochable, près du profil (écran HDR seulement).
    HdrChip(ui.hdrState, ui.hdrChoice, { ui.actions.setHdr(!ui.hdrChoice) }, icon = true)
    MicChip(ui)
    // La caméra de l'appareil (seulement si l'ordinateur la propose).
    CameraButton(ui)
    GlassButton(stringResource(if (ui.directTouch) R.string.touch_direct else R.string.touch_trackpad), { ui.actions.setDirectTouch(!ui.directTouch) })
    GlassButton(stringResource(R.string.pad_on_screen), { ui.actions.setOnScreenPad(!ui.padShown) }, selected = ui.padShown)
    GlassButton(
        stringResource(listOf(R.string.session_mouse_auto, R.string.mouse_desktop, R.string.mouse_game)[ui.mouseMode]),
        { ui.actions.setMouseMode((ui.mouseMode + 1) % 3) },
    )
    // « Stylet », après la souris (seulement avec un stylet, face à un ordinateur qui le reçoit).
    PenChip(ui)
    screenChoice(ui)?.let { c -> GlassButton(stringResource(R.string.session_screen, c.index + 1, c.width, c.height), { ui.actions.pickDisplay(c.next) }) }
    BarIcon(KnIcons.keyboard, stringResource(R.string.session_keyboard)) { ui.actions.openKeyboard(true) }
    GlassButton(stringResource(R.string.session_keys), { ui.keysOpen = true })
    ShortcutsBarButton(ui)
}

/**
 * La barre réduite d'un invité (docs/link-ui.md, « Partage », comme le client web) : ce qui ne touche que
 * l'appareil (la latence et les statistiques, « Qualité de l'image » qui montre la qualité reçue), son rôle
 * (« Spectateur » sans aucun droit, « Joueur » dès qu'il en a un) et « Quitter le partage » ; la manette à l'écran
 * seulement avec les manettes ; le toucher, le mode de la souris, le clavier et les touches seulement avec le
 * clavier et la souris. Ni profil, ni réglages de l'ordinateur, ni presse-papiers.
 */
@Composable
private fun GuestBarItems(ui: SessionUi, sec: Second?, role: ShareRole, first: FocusRequester) {
    val s = LocalScale.current
    StatsCard(ui, sec, Modifier.focusRequester(first))
    QualityButton(ui)
    // « Micro » quand l'hôte laisse les invités parler.
    MicChip(ui)
    // Qui regarde, sur un PC à plusieurs écrans : « Écran » et celui qu'on regarde.
    ui.watch?.takeIf { it.screens.isNotEmpty() }?.let { w ->
        val shown by ui.state.watchDisplay.collectAsState()
        GlassButton(w.screen, { ui.watchScreenOpen = true }, selected = ui.watchScreenOpen, detail = w.screens.firstOrNull { it.first == shown }?.second)
    }
    Body(
        roleLabel(role), Modifier.clip(RoundedCornerShape(999.dp)).background(Kn.frost.copy(alpha = 0.06f)).padding(horizontal = s.dp(14f), vertical = s.dp(8f)),
        size = 14f, weight = 600, color = Kn.frost,
    )
    if (role.pads) GlassButton(stringResource(R.string.pad_on_screen), { ui.actions.setOnScreenPad(!ui.padShown) }, selected = ui.padShown)
    if (role.keyboardMouse) {
        GlassButton(stringResource(if (ui.directTouch) R.string.touch_direct else R.string.touch_trackpad), { ui.actions.setDirectTouch(!ui.directTouch) })
        GlassButton(
            stringResource(listOf(R.string.session_mouse_auto, R.string.mouse_desktop, R.string.mouse_game)[ui.mouseMode]),
            { ui.actions.setMouseMode((ui.mouseMode + 1) % 3) },
        )
        // Le stylet est la souris : un invité l'a avec le clavier et la souris.
        PenChip(ui)
        BarIcon(KnIcons.keyboard, stringResource(R.string.session_keyboard)) { ui.actions.openKeyboard(true) }
        GlassButton(stringResource(R.string.session_keys), { ui.keysOpen = true })
    }
    // Les raccourcis de l'app (statistiques, micro, quitter…) valent quel que soit son rôle.
    ShortcutsBarButton(ui)
}

/**
 * « Raccourcis » dans la partie qui défile de la barre au toucher (docs/link-ui.md, « Raccourcis ») : seulement quand
 * un clavier ou une manette est branché ; il ouvre la liste.
 */
@Composable
internal fun ShortcutsBarButton(ui: SessionUi) {
    val t = ui.shortcutTexts ?: return
    if (!ui.keyboardPlugged && !ui.padPlugged) return
    val s = LocalScale.current
    GlassButton(t.entry, { ui.actions.openShortcuts() }, selected = ui.shortcutsOpen, leading = { KnIcon(KnIcons.help, size = 16f); Spacer(Modifier.width(s.dp(6f))) })
}

/** La tuile « Raccourcis » d'un menu au téléviseur, après « Touches » ; avec un clavier, le raccourci en sous-titre. */
@Composable
internal fun ShortcutsTile(ui: SessionUi) {
    val t = ui.shortcutTexts ?: return
    Tile(KnIcons.help, t.entry, t.shortcut.ifEmpty { null }) { ui.actions.openShortcuts() }
}

/**
 * « Qualité de l'image » d'un invité : montre la qualité reçue (« 1080p · 60 Hz », écrite par le cœur) et ouvre
 * [QualitySheet] pour en changer. Tant que la Station ne dit pas la taille de l'image, aucune qualité n'est montrée.
 */
@Composable
private fun QualityButton(ui: SessionUi) {
    val image by ui.state.shareImage.collectAsState()
    GlassButton(stringResource(R.string.share_quality_title), { ui.qualityOpen = true }, selected = ui.qualityOpen, detail = image?.label)
}

/**
 * La feuille « Qualité de l'image » d'un invité : les cinq choix (« Auto », « Comme l'hôte », « 4K · 60 Hz »,
 * « 1080p · 60 Hz », « 720p · 30 Hz »), celui qu'il a choisi allumé, et la qualité reçue quand la Station la dit. Choisir relance son
 * image seulement (jamais celle de l'hôte), puis la feuille se ferme.
 */
@Composable
private fun QualitySheet(ui: SessionUi, modifier: Modifier) {
    val s = LocalScale.current
    val chosen by ui.state.shareQuality.collectAsState()
    val image by ui.state.shareImage.collectAsState()
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    // Pleine, comme le panneau du partage : par-dessus le menu du téléviseur, le verre laisserait transparaître les tuiles.
    Column(modifier.padding(s.dp(20f)).widthIn(max = s.dp(720f)).opaquePanel().verticalScroll(rememberScrollState()).padding(s.dp(22f)), verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
        Eyebrow(stringResource(R.string.share_quality_title))
        image?.label?.let { Mono(it, size = 14f, color = Kn.spectre) }
        QualityChoices(chosen, { ui.actions.setShareQuality(it); ui.qualityOpen = false }, focus = first)
        GlassButton(stringResource(R.string.session_close), { ui.qualityOpen = false })
    }
}

/** « Quitter le partage » d'un invité, « Arrêter de regarder » de qui regarde, « Se déconnecter » sinon. */
@Composable
private fun leaveLabel(ui: SessionUi): String = when {
    ui.watch != null -> ui.watch.stop
    ui.guest -> stringResource(R.string.share_leave)
    else -> stringResource(R.string.session_disconnect)
}

/**
 * La feuille « Écran » de qui regarde (docs/link-ui.md, « Regarder, barre ») : les écrans du PC (« Écran 1 — 3840 ×
 * 2160 », le principal d'abord), celui qu'on regarde allumé. En choisir un autre relance l'image sur lui, puis la
 * feuille se ferme.
 */
@Composable
private fun WatchScreenSheet(ui: SessionUi, watch: WatchUi, modifier: Modifier) {
    val s = LocalScale.current
    val shown by ui.state.watchDisplay.collectAsState()
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    Column(modifier.padding(s.dp(20f)).widthIn(max = s.dp(720f)).opaquePanel().verticalScroll(rememberScrollState()).padding(s.dp(22f)), verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
        Eyebrow(watch.screen)
        watch.screens.forEachIndexed { i, (id, label) ->
            GlassButton(
                label, { if (id != shown) ui.actions.watchScreen(id); ui.watchScreenOpen = false },
                if (i == 0) Modifier.focusRequester(first) else Modifier, selected = id == shown,
            )
        }
        GlassButton(stringResource(R.string.session_close), { ui.watchScreenOpen = false })
    }
}

/**
 * « Partager » ; un partage ouvert se voit aussi par sa pastille (« 2 invités »), qui rouvre le panneau. Dans la
 * partie fixe de la barre, à côté de « Se déconnecter » : on les voit sans la faire défiler. [compact] : un petit
 * écran, « Partager » n'a que son icône (nommée pour l'accessibilité).
 *
 * Impossible (Station trop ancienne, partage coupé), il est estompé mais reste sélectionnable : au toucher et à la
 * télécommande il ouvre le panneau réduit à la raison ; à la souris il est inactif et son infobulle dit pourquoi
 * (`SessionActivity.share`).
 */
@Composable
private fun ShareItems(ui: SessionUi, compact: Boolean) {
    val s = LocalScale.current
    val share by ui.state.share.collectAsState()
    val label = stringResource(R.string.share_button)
    val dim = if (ui.shareUsable) 1f else 0.5f
    WithReason(if (ui.shareUsable) null else ui.shareUnavailable) {
        if (compact) {
            val shape = RoundedCornerShape(12.dp)
            FocusCard({ ui.actions.share() }, Modifier.semantics { contentDescription = label }, shape = shape) {
                Box(Modifier.alpha(dim).background(if (share != null) Kn.spectre.copy(alpha = 0.22f) else Kn.frost.copy(alpha = 0.07f)).padding(s.dp(10f))) {
                    KnIcon(KnIcons.share, size = 18f, tint = Kn.frost)
                }
            }
        } else {
            GlassButton(
                label, { ui.actions.share() }, Modifier.alpha(dim),
                selected = share != null,
                leading = { KnIcon(KnIcons.share, size = 16f); Spacer(Modifier.width(s.dp(6f))) },
            )
        }
    }
    // La pastille, à partir d'un invité (jamais « 0 invité ») : elle rouvre le panneau.
    share?.takeIf { it.guests.isNotEmpty() }?.let { GlassButton(guestsLabel(it.guests.size), { ui.actions.share() }, selected = true) }
    // Les demandes venues par le relais ont la leur, à côté (« 1 demande ») : elle rouvre aussi le panneau.
    share?.takeIf { it.requests.isNotEmpty() }?.let { GlassButton(requestsLabel(it.requests.size), { ui.actions.share() }, selected = true) }
}

/**
 * La puce « Par le relais » (docs/link-ui.md, « Hors de chez vous »), dans la partie toujours visible de la barre ;
 * un toucher ouvre les statistiques, où la ligne « Chemin » dit lequel (« Par le relais (TCP) » compris). Rien sur le réseau.
 */
@Composable
private fun RouteChip(ui: SessionUi) {
    val s = LocalScale.current
    val route by ui.state.route.collectAsState()
    if (route?.viaRelay != true) return
    GlassButton(
        Core.routeLabel(RouteTransport.RELAY), { ui.statsOpen = !ui.statsOpen }, selected = true,
        leading = { KnIcon(KnIcons.network, size = 16f); Spacer(Modifier.width(s.dp(6f))) },
    )
}


/** L'infobulle d'un élément inactif à la souris : [reason], au survol ; sans raison, l'élément seul. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun WithReason(reason: String?, content: @Composable () -> Unit) {
    if (reason == null) {
        content()
        return
    }
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.Below),
        tooltip = { PlainTooltip(containerColor = Kn.panel, contentColor = Kn.frost) { Body(reason, size = 13f) } },
        state = rememberTooltipState(),
    ) { content() }
}

/** « Spectateur » (aucun droit) ou « Joueur » (un droit au moins : les manettes, le clavier et la souris, ou les deux). */
@Composable
fun roleLabel(role: ShareRole) = stringResource(if (role.plays) R.string.share_role_player else R.string.share_role_spectator)

/** « 0 invité », « 1 invité », « 2 invités » (le pluriel suit la langue de l'app). */
@Composable
fun guestsLabel(count: Int) = pluralStringResource(R.plurals.share_guests, count, count)

/** « 1 demande », « 2 demandes » (le pluriel suit la langue de l'app) : les invités venus par le relais qui attendent l'hôte. */
@Composable
fun requestsLabel(count: Int) = pluralStringResource(R.plurals.share_requests, count, count)

/** L'écran de l'ordinateur à l'image : son rang, sa taille, et le suivant (un toucher passe à lui). */
private class ScreenChoice(val index: Int, val count: Int, val width: Int, val height: Int, val next: Int)

/** Sans écran virtuel, quand l'ordinateur a plusieurs écrans ; `null` sinon. */
@Composable
private fun screenChoice(ui: SessionUi): ScreenChoice? {
    val list by ui.state.displays.collectAsState()
    val shown by ui.state.display.collectAsState()
    val virtual by ui.state.virtualDisplay.collectAsState()
    if (virtual || list.size < 2) return null
    val i = list.indexOfFirst { it.id == shown?.id }.coerceAtLeast(0)
    return ScreenChoice(i, list.size, list[i].width, list[i].height, list[(i + 1) % list.size].id)
}

@Composable
internal fun BarIcon(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, onClick: () -> Unit) {
    val s = LocalScale.current
    FocusCard(onClick, Modifier.semantics { contentDescription = label }, shape = RoundedCornerShape(12.dp)) {
        Box(Modifier.background(Kn.frost.copy(alpha = 0.07f)).padding(s.dp(10f))) { KnIcon(icon, size = 18f) }
    }
}

/**
 * Au-dessus du clavier de l'écran : Échap, Tab, Ctrl, Alt et ⊞ collants,
 * flèches, F1 à F12, Ctrl + Alt + Suppr (face à un Mac : ⌃, ⌥, ⌘ et
 * ⌥ ⌘ Échap) ; et le champ invisible qui reçoit le texte tapé (envoyé en
 * Unicode) et l'effacement.
 */
@Composable
private fun KeyRow(ui: SessionUi, modifier: Modifier) {
    val s = LocalScale.current
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    // Le champ garde toujours un caractère : l'effacement se voit comme une suppression.
    var value by remember { mutableStateOf(TextFieldValue(" ", TextRange(1))) }
    val keys = ui.keyboardKeys
    LaunchedEffect(keys) { focus.requestFocus(); keyboard?.show() }
    FoldWithSystemKeyboard(ui)
    Column(modifier.fillMaxWidth()) {
        BasicTextField(
            value,
            onValueChange = { v ->
                val t = v.text
                when {
                    t.isEmpty() -> ui.actions.key(Sc.BACKSPACE)
                    t.length > 1 -> {
                        val typed = t.substring(1)
                        if (typed == "\n") ui.actions.key(Sc.ENTER) else ui.actions.text(typed)
                    }
                }
                value = TextFieldValue(" ", TextRange(1))
            },
            modifier = Modifier.size(1.dp).alpha(0f).focusRequester(focus).onPreviewKeyEvent { e ->
                if (e.type == KeyEventType.KeyDown && e.key == Key.Enter) { ui.actions.key(Sc.ENTER); true } else false
            },
            textStyle = TextStyle(fontSize = 1.sp),
            keyboardOptions = keyboardOptions(keys),
            // Une seule ligne : la touche Entrée du clavier dit ce que demande le champ (« Rechercher », « OK »).
            keyboardActions = KeyboardActions { ui.actions.key(Sc.ENTER) },
            singleLine = keys != KeyboardKeys.TEXT,
        )
        Row(
            Modifier.fillMaxWidth().background(Kn.panel.copy(alpha = 0.95f)).horizontalScroll(rememberScrollState()).padding(s.dp(6f)),
            horizontalArrangement = Arrangement.spacedBy(s.dp(5f)),
        ) {
            // Un code PIN de Windows peut avoir des lettres.
            if (keys == KeyboardKeys.PIN) {
                val letters = stringResource(R.string.keyboard_letters)
                KeyCap("ABC", Modifier.semantics { contentDescription = letters }) { ui.actions.keyboardLetters() }
            }
            KeyCap(stringResource(R.string.keys_escape)) { ui.actions.key(Sc.ESC) }
            KeyCap("Tab") { ui.actions.key(Sc.TAB) }
            for ((code, label) in stickyKeys(ui.mac)) {
                KeyCap(label, selected = code in ui.sticky) { ui.sticky = if (code in ui.sticky) ui.sticky - code else ui.sticky + code }
            }
            KeyCap("←") { ui.actions.key(Sc.LEFT) }
            KeyCap("↑") { ui.actions.key(Sc.UP) }
            KeyCap("↓") { ui.actions.key(Sc.DOWN) }
            KeyCap("→") { ui.actions.key(Sc.RIGHT) }
            Sc.F.forEachIndexed { i, c -> KeyCap("F${i + 1}") { ui.actions.key(c) } }
            KeyCap(keysDetail(ui)) { ui.actions.shortcut(Shortcut.rowKey(ui.mac)) }
            KeyCap("✕") { ui.actions.openKeyboard(false) }
        }
    }
}

/** Le clavier d'Android pour ces touches ; [KeyboardKeys.TEXT] : celui d'avant l'ouverture automatique. */
internal fun keyboardOptions(keys: KeyboardKeys): KeyboardOptions = when (keys) {
    KeyboardKeys.TEXT -> KeyboardOptions.Default
    KeyboardKeys.PASSWORD -> KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password, imeAction = ImeAction.Done)
    KeyboardKeys.NUMBER -> KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Done)
    KeyboardKeys.SEARCH -> KeyboardOptions(imeAction = ImeAction.Search)
    KeyboardKeys.PIN -> KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done)
}

/** Le temps laissé au clavier d'Android pour finir de s'ouvrir avant de le croire replié. */
private const val FOLD_CONFIRM_MS = 300L

/**
 * Un clavier ouvert par l'ordinateur et replié par sa propre touche (flèche vers le bas, geste Retour) : la rangée part
 * avec lui, et un nouveau toucher dans le champ le rouvre. Ouvert à la main, la rangée reste, comme avant.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FoldWithSystemKeyboard(ui: SessionUi) {
    val shown = WindowInsets.isImeVisible
    val view = LocalView.current
    var seen by remember { mutableStateOf(false) }
    LaunchedEffect(shown) {
        if (shown) {
            seen = true
        } else if (seen && ui.keyboardAuto) {
            // Android l'annonce aussi caché un instant pendant l'animation qui l'ouvre : un repli dure.
            delay(FOLD_CONFIRM_MS)
            val still = ViewCompat.getRootWindowInsets(view)?.isVisible(WindowInsetsCompat.Type.ime()) == true
            if (!still && ui.keyboardAuto) ui.actions.openKeyboard(false)
        }
    }
}

@Composable
private fun KeyCap(label: String, modifier: Modifier = Modifier, selected: Boolean = false, onClick: () -> Unit) {
    val s = LocalScale.current
    FocusCard(onClick, modifier, shape = RoundedCornerShape(8.dp)) {
        Box(Modifier.background(if (selected) Kn.spectre.copy(alpha = 0.3f) else Kn.frost.copy(alpha = 0.08f)).padding(horizontal = s.dp(11f), vertical = s.dp(8f))) {
            Mono(label, size = 12f, color = Kn.frost)
        }
    }
}

// MARK: - Téléviseur

@Composable
private fun TvMenu(ui: SessionUi, capsulesBottom: Int) {
    val s = LocalScale.current
    // Sous les avis et leurs boutons (« Remettre 2560 × 1440 », « Passer en HEVC ») : jamais l'un sur l'autre.
    val top = with(LocalDensity.current) { capsulesBottom.toDp() }
    val sec by ui.state.second.collectAsState()
    val mode by ui.state.mode.collectAsState()
    val audio by ui.state.audioOutput.collectAsState()
    val role by ui.state.shareRole.collectAsState()
    val first = remember { FocusRequester() }
    // Le focus sur « Reprendre » à l'ouverture, et de nouveau quand la liste des raccourcis se referme.
    LaunchedEffect(ui.shortcutsOpen) { if (!ui.shortcutsOpen) runCatching { first.requestFocus() } }
    Box(Modifier.fillMaxSize().background(Kn.ink.copy(alpha = 0.72f)).padding(top = if (top > s.dp(14f)) top - s.dp(14f) else 0.dp)) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = s.dp(32f), vertical = s.dp(28f)), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(s.dp(16f))) {
            // La santé du flux ne touche que l'appareil : un invité l'a aussi (mais ni profil ni réglages de l'ordinateur).
            // Sur une ligne, textes du système agrandis compris.
            val health = 15f * (1.05f / LocalDensity.current.fontScale).coerceAtMost(1f)
            Row(Modifier.panel(999.dp).padding(horizontal = s.dp(26f), vertical = s.dp(12f)), horizontalArrangement = Arrangement.spacedBy(s.dp(26f)), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(s.dp(8f)).clip(CircleShape).background(Kn.spectre))
                Mono(sec?.latencyMs?.let { fmt("%.1f ms", it) } ?: "—", size = health, color = Kn.frost)
                Mono(stringResource(R.string.session_fps, sec?.fps ?: 0), size = health, color = Kn.frost)
                Mono(fmt("%.0f Mbit/s", sec?.mbps ?: 0.0), size = health, color = Kn.frost)
                mode?.let { (w, h, r) -> Mono("$w × $h · $r Hz", size = health, color = Kn.frost) }
                Mono(stringResource(R.string.session_losses, (sec?.lostFrames ?: 0) + (sec?.holes ?: 0)), size = health)
            }
            Eyebrow(
                when {
                    ui.console != null -> ui.hostName
                    ui.guest -> "${ui.hostName} · ${roleLabel(role)}"
                    ui.borrower -> "${ui.hostName} · ${stringResource(R.string.lend_lent_by, ui.lender)}"
                    else -> "${ui.hostName} · ${profileLabel(ui.profile)}"
                },
            )
            when {
                ui.console != null -> ConsoleTiles(ui, ui.console, first)
                ui.guest -> GuestTiles(ui, role, first, audio)
                ui.borrower -> BorrowerTiles(ui, first, audio)
                else -> TvTiles(ui, first, audio)
            }
        }
    }
}

/**
 * Le menu d'un invité : reprendre, le son, les statistiques et « Qualité de l'image » (ce qui ne touche que
 * l'appareil), puis ce que son rôle permet (la souris, le texte et les touches avec le clavier et la souris), et
 * quitter le partage.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun GuestTiles(ui: SessionUi, role: ShareRole, first: FocusRequester, audio: Pair<Int, Double>?) {
    val s = LocalScale.current
    val image by ui.state.shareImage.collectAsState()
    val chosen by ui.state.shareQuality.collectAsState()
    val route by ui.state.route.collectAsState()
    FlowRow(Modifier.widthIn(max = s.dp(900f)), horizontalArrangement = Arrangement.spacedBy(s.dp(14f), Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(s.dp(14f)), maxItemsInEachRow = 5) {
        Tile(KnIcons.play, stringResource(R.string.session_resume), null, Modifier.focusRequester(first), primary = true) { ui.actions.resume() }
        // Par le relais (hors de chez vous) : une tuile, comme la puce de la barre ; elle ouvre les statistiques (« Chemin »).
        if (route?.viaRelay == true) Tile(KnIcons.network, Core.routeLabel(RouteTransport.RELAY), null, selected = true) { ui.statsOpen = !ui.statsOpen }
        Tile(KnIcons.sound, stringResource(R.string.session_sound), audio?.let { (c, _) -> stringResource(R.string.session_sound_channels, c) }) { ui.statsOpen = !ui.statsOpen }
        Tile(KnIcons.pulse, stringResource(R.string.session_stats), null) { ui.statsOpen = !ui.statsOpen }
        // La qualité reçue (« 1080p · 60 Hz ») quand la Station la dit, sinon celle qu'on a choisie (« Auto »).
        Tile(KnIcons.screen, stringResource(R.string.share_quality_title), image?.label ?: qualityLabel(chosen)) { ui.qualityOpen = true }
        ui.watch?.takeIf { it.screens.isNotEmpty() }?.let { w ->
            val shown by ui.state.watchDisplay.collectAsState()
            Tile(KnIcons.screen, w.screen, w.screens.firstOrNull { it.first == shown }?.second) { ui.watchScreenOpen = true }
        }
        if (role.keyboardMouse) {
            Tile(KnIcons.remote, stringResource(R.string.session_remote_mouse), stringResource(if (ui.remoteMouse) R.string.session_on else R.string.session_off), selected = ui.remoteMouse) { ui.actions.setRemoteMouse(!ui.remoteMouse) }
            Tile(KnIcons.gamepad, stringResource(R.string.session_pad_mouse), stringResource(if (ui.padMouse) R.string.session_on else R.string.session_off), selected = ui.padMouse) { ui.actions.setPadMouse(!ui.padMouse) }
            PenTile(ui)
            Tile(KnIcons.keyboard, stringResource(R.string.session_type_text), null) { ui.typing = true }
            Tile(KnIcons.keys, stringResource(R.string.session_keys), stringResource(R.string.keys_ctrl_alt_del_short)) { ui.keysOpen = true }
        }
        ShortcutsTile(ui)
        // L'ordinateur enregistre la session : la tuile inactive.
        RecordingTile(ui)
        Tile(KnIcons.exit, leaveLabel(ui), null, danger = true) { ui.actions.quit() }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TvTiles(ui: SessionUi, first: FocusRequester, audio: Pair<Int, Double>?) {
    val s = LocalScale.current
    val share by ui.state.share.collectAsState()
    val route by ui.state.route.collectAsState()
    FlowRow(Modifier.widthIn(max = s.dp(900f)), horizontalArrangement = Arrangement.spacedBy(s.dp(14f), Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(s.dp(14f)), maxItemsInEachRow = 5) {
        Tile(KnIcons.play, stringResource(R.string.session_resume), null, Modifier.focusRequester(first), primary = true) { ui.actions.resume() }
        if (route?.viaRelay == true) Tile(KnIcons.network, Core.routeLabel(RouteTransport.RELAY), null, selected = true) { ui.statsOpen = !ui.statsOpen }
        PyroTile(ui)
        Profile.entries.forEach { p ->
            if (p != ui.profile) Tile(if (p == Profile.AUTO) KnIcons.sparkles else KnIcons.screen, profileLabel(p), stringResource(R.string.session_switch_profile)) { ui.actions.setProfile(p) }
        }
        HdrTile(ui)
        Tile(KnIcons.sound, stringResource(R.string.session_sound), audio?.let { (c, _) -> stringResource(R.string.session_sound_channels, c) }) { ui.statsOpen = !ui.statsOpen }
        Tile(KnIcons.remote, stringResource(R.string.session_remote_mouse), stringResource(if (ui.remoteMouse) R.string.session_on else R.string.session_off), selected = ui.remoteMouse) { ui.actions.setRemoteMouse(!ui.remoteMouse) }
        Tile(KnIcons.gamepad, stringResource(R.string.session_pad_mouse), stringResource(if (ui.padMouse) R.string.session_on else R.string.session_off), selected = ui.padMouse) { ui.actions.setPadMouse(!ui.padMouse) }
        PenTile(ui)
        // Le menu reste ouvert : on passe d'un écran à l'autre en voyant l'image derrière.
        screenChoice(ui)?.let { c -> Tile(KnIcons.screen, stringResource(R.string.session_computer_screen), "${c.index + 1} / ${c.count} · ${c.width} × ${c.height}") { ui.actions.pickDisplay(c.next) } }
        Tile(KnIcons.keyboard, stringResource(R.string.session_type_text), null) { ui.typing = true }
        Tile(KnIcons.keys, stringResource(R.string.session_keys), keysDetail(ui)) { ui.keysOpen = true }
        ShortcutsTile(ui)
        // Sous-titre de la tuile (link-ui) : les demandes d'abord, puis les invités (« 1 demande · 2 invités » ; sans
        // pastille dans un menu à tuiles, c'est ce qui les montre à l'hôte) ; ni l'un ni l'autre : le code du partage
        // ouvert, sinon « Code et QR code ». Impossible : estompée, mais sélectionnable (OK ouvre le panneau réduit à la raison).
        val open = share
        val shareDetail = when {
            open == null -> stringResource(R.string.share_tile_detail)
            open.requests.isNotEmpty() || open.guests.isNotEmpty() ->
                listOfNotNull(
                    open.requests.takeIf { it.isNotEmpty() }?.let { requestsLabel(it.size) },
                    open.guests.takeIf { it.isNotEmpty() }?.let { guestsLabel(it.size) },
                ).joinToString(" · ")
            else -> open.codeText
        }
        Tile(KnIcons.share, stringResource(R.string.share_button), shareDetail, selected = share != null, dimmed = !ui.shareUsable) { ui.actions.share() }
        LendTile(ui)
        RecordingTile(ui)
        Tile(KnIcons.pulse, stringResource(R.string.session_stats), null) { ui.statsOpen = !ui.statsOpen }
        // APK d'essai seulement (PadTrial).
        ui.state.trial.collectAsState().value?.let { t -> Tile(KnIcons.pulse, stringResource(R.string.stats_row_trial), stringResource(t.label), selected = t != PadTrial.NORMAL) { ui.actions.nextTrial() } }
        Tile(KnIcons.exit, stringResource(R.string.session_disconnect), null, danger = true) { ui.actions.quit() }
    }
}

/**
 * « HDR » au menu du téléviseur (écran HDR seulement) : allumé ou éteint ; estompée quand le HDR n'est pas possible
 * (la raison est dans Réglages › Image).
 */
@Composable
internal fun HdrTile(ui: SessionUi) {
    val state = ui.hdrState
    if (!state.shown) return
    val on = state.on(ui.hdrChoice)
    Tile(KnIcons.sparkle, stringResource(R.string.hdr), stringResource(if (on) R.string.hdr_tile_on else R.string.hdr_tile_off), selected = on, dimmed = !state.available) {
        if (state.available) ui.actions.setHdr(!ui.hdrChoice)
    }
}

/** La largeur d'une tuile et sa marge : cinq tuiles font toute la largeur du menu. */
private const val tileWidth = 168f
private const val tilePad = 14f

@Composable
internal fun Tile(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, detail: String?, modifier: Modifier = Modifier, primary: Boolean = false, selected: Boolean = false, danger: Boolean = false, dimmed: Boolean = false, onClick: () -> Unit) {
    val s = LocalScale.current
    // Le texte du système agrandi : la tuile grandit en hauteur avec lui ; le titre, jamais un mot coupé en deux.
    val grow = LocalDensity.current.fontScale.coerceIn(1f, 2f)
    // Estompée, une tuile reste atteignable et sélectionnable à la télécommande.
    FocusCard(onClick, modifier.width(s.dp(tileWidth)).height(s.dp(104f * grow)), shape = RoundedCornerShape(16.dp)) { focused ->
        Column(
            Modifier.fillMaxSize().alpha(if (dimmed) 0.5f else 1f).background(if (focused && danger) Kn.danger else if (focused) Kn.neonCore else if (danger) Kn.danger.copy(alpha = 0.22f) else if (selected) Kn.spectre.copy(alpha = 0.22f) else Kn.panel.copy(alpha = 0.92f)).padding(s.dp(tilePad)),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            KnIcon(icon, tint = if (focused) Kn.ink else if (danger) Kn.danger else Kn.frost, size = 22f)
            Column(verticalArrangement = Arrangement.spacedBy(s.dp(2f))) {
                BasicText(
                    title, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    style = TextStyle(
                        color = if (focused) Kn.ink else if (danger) Kn.danger else Kn.frost, fontFamily = KnFonts.text,
                        fontSize = s.sp(15f), fontWeight = FontWeight(600), lineHeight = 1.4.em,
                    ),
                    autoSize = WordFit(8f * s.unit, 15f * s.unit),
                )
                // Deux lignes au besoin (« 2 demandes · 4 invités », « 1 / 2 · 3840 × 2160 »).
                detail?.let { Mono(it, size = 10f, color = if (focused) Kn.ink2 else Kn.frost2, maxLines = 2) }
            }
        }
    }
}

// MARK: - Feuilles

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KeysSheet(ui: SessionUi, modifier: Modifier) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    // Face à une Station Mac, ses touches à la place de celles d'un PC (docs/link-ui.md).
    val items = Shortcut.menu(ui.mac).map { Triple(it, shortcutLabel(it), shortcutHint(it)) }
    Column(modifier.padding(s.dp(20f)).panel(22.dp).verticalScroll(rememberScrollState()).padding(s.dp(22f)).widthIn(max = s.dp(720f)), verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
        Eyebrow(stringResource(R.string.session_keys))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(8f))) {
            items.forEachIndexed { i, (sc, label, hint) ->
                GlassButton(label, { ui.actions.shortcut(sc); ui.keysOpen = false }, if (i == 0) Modifier.focusRequester(first) else Modifier, detail = hint)
            }
        }
        GlassButton(stringResource(R.string.session_close), { ui.keysOpen = false })
    }
}

/** Le nom d'un raccourci du menu Touches. */
@Composable
private fun shortcutLabel(s: Shortcut): String = when (s) {
    Shortcut.CTRL_ALT_DEL -> stringResource(R.string.keys_ctrl_alt_del)
    Shortcut.ALT_TAB -> "Alt + Tab"
    Shortcut.WIN -> stringResource(R.string.keys_win)
    Shortcut.WIN_D -> "⊞ + D"
    Shortcut.WIN_L -> "⊞ + L"
    Shortcut.PRINT -> stringResource(R.string.keys_print)
    Shortcut.ALT_F4 -> "Alt + F4"
    Shortcut.TASK_MANAGER -> stringResource(R.string.keys_task_manager)
    Shortcut.F11 -> "F11"
    Shortcut.ESC -> stringResource(R.string.keys_escape)
    Shortcut.MAC_SWITCH_APP -> stringResource(R.string.keys_mac_switch)
    Shortcut.MAC_SPOTLIGHT -> stringResource(R.string.keys_mac_spotlight)
    Shortcut.MAC_LOCK -> stringResource(R.string.keys_mac_lock)
    Shortcut.MAC_SCREENSHOT -> stringResource(R.string.keys_mac_screenshot)
    Shortcut.MAC_FORCE_QUIT -> stringResource(R.string.keys_mac_force_quit)
}

/** L'indication d'un raccourci, en petit dessous (« verrouiller, changer », « menu Démarrer »…) ; nulle pour Échap et face à un Mac. */
@Composable
private fun shortcutHint(s: Shortcut): String? = when (s) {
    Shortcut.CTRL_ALT_DEL -> stringResource(R.string.keys_hint_ctrl_alt_del)
    Shortcut.WIN -> stringResource(R.string.keys_hint_win)
    Shortcut.ALT_TAB -> stringResource(R.string.keys_hint_alt_tab)
    Shortcut.PRINT -> stringResource(R.string.keys_hint_print)
    Shortcut.WIN_D -> stringResource(R.string.keys_hint_win_d)
    Shortcut.WIN_L -> stringResource(R.string.keys_hint_win_l)
    Shortcut.ALT_F4 -> stringResource(R.string.keys_hint_alt_f4)
    Shortcut.TASK_MANAGER -> stringResource(R.string.keys_hint_task_manager)
    Shortcut.F11 -> stringResource(R.string.keys_hint_f11)
    else -> null
}

/** La touche que montrent la tuile « Touches » et la rangée du clavier de l'écran : « Ctrl+Alt+Suppr », « ⌥ ⌘ Échap » face à un Mac. */
@Composable
internal fun keysDetail(ui: SessionUi): String = stringResource(if (ui.mac) R.string.keys_mac_force_quit else R.string.keys_ctrl_alt_del_short)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TypeText(ui: SessionUi, modifier: Modifier) {
    val s = LocalScale.current
    var text by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Column(modifier.padding(s.dp(20f)).panel(22.dp).verticalScroll(rememberScrollState()).padding(s.dp(22f)).widthIn(min = s.dp(420f), max = s.dp(720f)), verticalArrangement = Arrangement.spacedBy(s.dp(14f))) {
        Eyebrow(stringResource(R.string.session_type_text))
        BasicTextField(
            text, { text = it },
            Modifier.fillMaxWidth().background(Kn.frost.copy(alpha = 0.06f), RoundedCornerShape(10.dp)).padding(s.dp(14f)).focusRequester(focus),
            textStyle = TextStyle(color = Kn.frost, fontSize = s.sp(18f)),
            singleLine = true,
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(s.dp(10f)), verticalArrangement = Arrangement.spacedBy(s.dp(10f)), itemVerticalAlignment = Alignment.CenterVertically) {
            PrimaryButton(stringResource(R.string.session_send), { ui.actions.text(text); text = ""; ui.typing = false })
            GlassButton(stringResource(R.string.session_send_enter), { ui.actions.text(text); ui.actions.key(Sc.ENTER); text = ""; ui.typing = false })
            GlassButton(stringResource(R.string.session_close), { ui.typing = false })
        }
    }
}

/** Mesures détaillées : trajet d'une image, pertes, aller-retour, décodeur, son. */
@Composable
private fun Stats(ui: SessionUi, modifier: Modifier) {
    // Une session d'ordinateur : le panneau complet de link-ui (StatsPanel.kt).
    val c = ui.console ?: return SessionStatsPanel(ui, modifier)
    // Une console : ce qui est demandé, ce qui arrive, les images perdues et réparées, le chemin.
    val s = LocalScale.current
    val route by ui.state.route.collectAsState()
    Column(modifier.panel(18.dp).padding(s.dp(16f)).widthIn(max = s.dp(340f)), verticalArrangement = Arrangement.spacedBy(s.dp(5f))) {
        Eyebrow(stringResource(R.string.session_stats))
        ConsoleStatsLines(c)
        route?.let { Mono(stringResource(R.string.stats_path, Core.routeLabel(it.transport)), size = 11f) }
        if (!ui.tv) GlassButton(stringResource(R.string.session_close), { ui.statsOpen = false })
    }
}

@Composable
private fun EndedCard(ui: SessionUi, e: Ended, modifier: Modifier) {
    if (ui.borrower) {
        BorrowEndedCard(ui, e, modifier)
        return
    }
    val s = LocalScale.current
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Column(modifier.padding(s.dp(20f)).panel(22.dp).verticalScroll(rememberScrollState()).padding(s.dp(24f)).widthIn(max = s.dp(620f)), verticalArrangement = Arrangement.spacedBy(s.dp(12f))) {
        // Avant la première image, c'est la connexion qui a échoué ; la raison, en une phrase.
        val failed = ui.state.firstImageAt.get() == 0L
        Title(stringResource(if (failed) R.string.session_failed else R.string.session_ended_title), size = 24f)
        // La fin d'un partage est une phrase du cœur, avec le nom de l'hôte (« iPhone de Léa a arrêté le partage. ») : telle quelle.
        val text = e.error ?: ""
        Body(if (text == ui.state.shareEndText) text else sentence(text), color = Kn.frost2, size = 15f)
        if (e.displayRestored == false || e.audioRestored == false) Body(stringResource(R.string.session_not_restored), color = Kn.warn, size = 13f)
        PrimaryButton(stringResource(R.string.session_back_home), { ui.actions.quit() }, Modifier.focusRequester(focus))
    }
}

/** Un message du cœur (« l'ordinateur ne répond plus ») en phrase : majuscule, point final. */
internal fun sentence(m: String): String {
    val t = m.trim()
    if (t.isEmpty()) return t
    val first = t.replaceFirstChar { it.uppercase() }
    return if (first.last() in ".!?…") first else "$first."
}
