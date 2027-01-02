package fr.leslignesclaires.kybernow.session

import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.focus.focusProperties
import androidx.compose.foundation.focusGroup
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import androidx.compose.runtime.snapshotFlow
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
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
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.sp
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import kotlinx.coroutines.delay
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Appearance
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.AppFrame
import fr.leslignesclaires.kybernow.session.bar.Witnesses
import fr.leslignesclaires.kybernow.session.bar.TvBoard
import fr.leslignesclaires.kybernow.session.bar.Sign
import fr.leslignesclaires.kybernow.session.bar.Questions
import fr.leslignesclaires.kybernow.session.bar.Pinned
import fr.leslignesclaires.kybernow.session.bar.Notices
import fr.leslignesclaires.kybernow.session.bar.Glass
import fr.leslignesclaires.kybernow.session.bar.Drawer
import fr.leslignesclaires.kybernow.session.bar.Command
import fr.leslignesclaires.kybernow.core.LendAvailable
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.core.LendSteam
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
import fr.leslignesclaires.kybernow.session.bar.Panel
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.home.motorsLabel
import fr.leslignesclaires.kybernow.ui.panel

/** Ce qu'a donné « Copier le lien ». */
enum class ShareCopy { COPIED, FAILED }

/** Un autre ordinateur, dans le panneau de celui de la session. */
/** Un autre ordinateur, dans le panneau de celui-ci. [waking] : on le réveille ; [wakes] : on sait le faire. */
class Other(val name: String, val on: Boolean, val tint: fr.leslignesclaires.kybernow.ui.KnTokens.Tint, val id: String = "", val waking: Boolean = false, val wakes: Boolean = true)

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
    /** La teinte de l'ordinateur : la même qu'à l'accueil. */
    val tint: fr.leslignesclaires.kybernow.ui.KnTokens.Tint = fr.leslignesclaires.kybernow.ui.KnTokens.Tint.Spectre,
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
    private var menu by mutableStateOf(false)
    private var bar by mutableStateOf(false)
    /** Le menu de la télé ; fermé, son panneau l'est aussi. */
    var menuOpen: Boolean
        get() = menu
        set(v) { menu = v; if (!v) panel = null }
    /** Le tiroir du téléphone et de la tablette. */
    var barOpen: Boolean
        get() = bar
        set(v) { bar = v; if (!v) panel = null }
    /** Le panneau ouvert dans le menu ou le tiroir (docs/link-ui.md, « La session ») : un seul à la fois. */
    var panel by mutableStateOf<Panel?>(null)
    /** L'onglet de « Partager » : partager, prêter, enregistrer. */
    var shareTab by mutableStateOf(0)
    private fun panelIs(p: Panel, tab: Int? = null) = panel == p && (tab == null || shareTab == tab)
    private fun open(p: Panel, tab: Int? = null) { if (tab != null) shareTab = tab; if (tv) menu = true else bar = true; panel = p }
    /** Les réglages de l'ordinateur, tels que la session les suit ; nuls chez un invité, un ami et sur une console. */
    var settings by mutableStateOf<fr.leslignesclaires.kybernow.model.HostSettings?>(null)
    /** L'ordinateur propose PyroWave, encode l'AV1. */
    var pyroOffered by mutableStateOf(false)
    /** Ce que cet appareil décode, au-delà du H.264. */
    var hevc = true
    var av1 = false
    var av1Offered by mutableStateOf(false)
    /** Le son changé en session : il vaut à la prochaine connexion, et le dit. */
    var audioChanged by mutableStateOf(false)
    /** Les autres réglages changés en session et gardés pour la prochaine connexion. */
    val later = androidx.compose.runtime.mutableStateListOf<String>()
    fun keepLater(id: String) { if (id !in later) later += id }
    /** Une souris est branchée : son choix se montre. */
    var mousePlugged by mutableStateOf(false)
    /** « Garder à l'écran » : trois chiffres, en bas à droite. */
    var pinned by mutableStateOf(false)
    /** Partir arrêterait un enregistrement ou un partage : la question est posée. */
    private var asked by mutableStateOf(false)
    /** « Se déconnecter ? » ; refermée sans partir, l'ordinateur qui devait suivre est oublié. */
    var leaveAsk: Boolean
        get() = asked
        set(v) { asked = v; if (!v) next = null }
    /** La session a quelque chose à montrer par-dessus l'image ; faux : l'interface n'est même pas composée. */
    var overlaid by mutableStateOf(true)
    /** À la télé, Retour depuis un panneau : le focus revient sur « Reprendre ». */
    var recenter by mutableStateOf(0)
    /** À la télé : le focus est dans le panneau, pas sur la barre. */
    var inPanel by mutableStateOf(false)
    /** À la télé : l'avis à boutons affiché, que la flèche du haut atteint depuis la barre. */
    val notice = androidx.compose.ui.focus.FocusRequester()
    var noticeAsks by mutableStateOf(false)
    /** L'emprunt coupé : jusqu'à quand on peut y revenir (`elapsedRealtime`), et s'il a fini entre-temps. */
    var comeBackUntil by mutableStateOf(0L)
    var comeBackOver by mutableStateOf(false)
    /** Les appareils proches : « Ajouter un écran », la demande d'un autre appareil. Nul hors de la session d'un de ses ordinateurs. */
    var near: fr.leslignesclaires.kybernow.session.bar.SessionNear? = null
    /** Un autre appareil veut quelque chose de cet ordinateur : l'avis à montrer. */
    var nearAsks by mutableStateOf(false)
    /** Vitrine seulement : le panneau montre sa fin. */
    var bottom = false
    /** Les autres ordinateurs de la personne, et s'ils sont en ligne ; vide chez un invité ou un ami. */
    var others by mutableStateOf<List<Other>>(emptyList())
    /** Celui qui s'ouvrira à la fin de cette session ; nul : l'accueil. */
    var next: String? = null
    /** « Vibrations » ; nul : une console, qui a les siennes. */
    var vibrates by mutableStateOf<Boolean?>(null)
    /** Les réglages de l'ordinateur, ouverts par-dessus la session ; [settingsPage] : leur page, nulle sans ordinateur à soi. */
    var settingsOpen by mutableStateOf(false)
    var settingsPage: (@Composable () -> Unit)? = null
    /** « Texte net » demandé, et pourquoi il ne se choisit pas ; nul : chez un ami, on n'y touche pas. */
    var colours by mutableStateOf<fr.leslignesclaires.kybernow.model.SessionMode.Colours?>(null)
    /** « Couper le son ici », pour cette session. */
    var silent by mutableStateOf(false)
    /** L'image s'est déjà allégée : une fois par session. */
    var lightened by mutableStateOf(false)

    /** L'image peut encore s'alléger : plus grande que 1080p à 60 images par seconde, sur un écran fait pour la session. */
    fun canLighten(): Boolean { val m = state.mode.value ?: return false; return !guest && !borrower && !lightened && state.virtualDisplay.value && m.first.toLong() * m.second * maxOf(m.third, 60) > 1920L * 1080 * 60 }
    /** Vitrine seulement : le focus commence dans le panneau. */
    var inside = false
    /** Passer à un autre ordinateur : cette session finit d'abord, avec la même question qu'en partant. */
    fun goTo(id: String) { depart(id) }
    fun leave() { depart(null) }
    private fun depart(to: String?) { next = to; if (!guest && !borrower && (state.recording.value?.active == true || state.share.value?.guests?.isNotEmpty() == true)) leaveAsk = true else actions.quit() }
    var keyboardOpen by mutableStateOf(false)
    /** Ouvert par l'ordinateur sur un champ de texte (docs/clavier-automatique.md), et les touches de ce champ. */
    var keyboardAuto by mutableStateOf(false)
    var keyboardKeys by mutableStateOf(KeyboardKeys.TEXT)
    var statsOpen: Boolean
        get() = panelIs(Panel.STATS)
        set(v) { if (v) open(Panel.STATS) else if (panelIs(Panel.STATS)) panel = null }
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
    var qualityOpen: Boolean
        get() = guest && panelIs(Panel.PICTURE)
        set(v) { if (v) open(Panel.PICTURE) else if (qualityOpen) panel = null }
    /** Qui regarde : la feuille « Écran » (les écrans du PC, celui qu'on regarde coché) est ouverte. */
    var watchScreenOpen: Boolean
        get() = watch != null && panelIs(Panel.COMPUTER)
        set(v) { if (v) open(Panel.COMPUTER) else if (watchScreenOpen) panel = null }

    // KyberNow Share, côté hôte.
    /** Le panneau du partage (code, lien, QR code, invités) est ouvert. */
    var shareOpen: Boolean
        get() = panelIs(Panel.SHARE, 0)
        set(v) { if (v) open(Panel.SHARE, 0) else if (shareOpen) panel = null }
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
    var lendOpen: Boolean
        get() = panelIs(Panel.SHARE, 1)
        set(v) { if (v) open(Panel.SHARE, 1) else if (lendOpen) panel = null }
    /** Ce que « Prêter l'ordinateur… » peut faire, d'après l'info de l'ordinateur ; nul tant qu'on ne le sait pas. */
    var lendAvailable by mutableStateOf<LendAvailable?>(null)
    /** Un appel d'Admin du prêt est en cours. */
    var lendBusy by mutableStateOf(false)
    /** Le dernier refus d'Admin, dans le panneau du prêt. */
    var lendError by mutableStateOf<String?>(null)
    /** Le résultat de « Copier le lien » du code de prêt. */
    var lendCopy by mutableStateOf<ShareCopy?>(null)
    /** La durée choisie pour le prochain code ; nulle : celle que l'ordinateur propose ([LendView.proposed]). Et le compte Steam (proposé : le sien). */
    var lendDuration by mutableStateOf<LendDuration?>(null)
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
    val covering get() = leaving || !passageDone || menuOpen || barOpen || keyboardOpen || typing || leaveAsk || giveBackConfirm || shortcutsOpen || settingsOpen

    /** Quelque chose est à l'écran par-dessus l'image (l'avis des raccourcis compris, qui ne prend rien). */
    val anything get() = passageDone && !leaving && (covering || padShown || pinned || reminder != null || nearAsks || pyroBanner || otherNetwork || mic.sent)

    /** Suit ce qu'il y a à montrer ; [extra] : ce qu'une partie PlayStation ajoute. Au départ d'un menu, le temps de son mouvement. */
    suspend fun followOverlay(extra: () -> Boolean = { false }, show: (Boolean) -> Unit) {
        combine(snapshotFlow { anything || extra() }, state.capsule, state.witness, state.idle) { a, c, w, i -> a || c != null || (w || i?.visible == true) && passageDone && !leaving }.distinctUntilChanged().collectLatest { on ->
            if (!on) delay(380)
            overlaid = on
            show(on)
        }
    }

    /** La session s'arrête : plus un menu ni une feuille. */
    fun closeAll() {
        settingsOpen = false; menuOpen = false; barOpen = false; keyboardOpen = false; typing = false; leaveAsk = false; giveBackConfirm = false; pinned = false; shortcuts = null; reminder = null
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
    /** « Rester » : la session ne se ferme pas faute d'activité. */
    fun stay() {}
    fun quit()
    fun setProfile(p: Profile)
    /** « HDR » coché ou non en session : gardé pour cet ordinateur, l'image est relancée. */
    fun setHdr(on: Boolean) {}
    /** « Texte net » ou non : gardé pour cet ordinateur, l'image est relancée. Le HDR s'éteint avec lui. */
    fun setSharp(on: Boolean) {}
    /** « Tous les réglages » : ceux de l'ordinateur, par-dessus la session. */
    fun openSettings() {}
    /** L'agrandissement, allumé ou éteint ; l'allumer redonne sa chance à un appareil qui n'avait pas suivi. */
    fun setUpscale(on: Boolean) {}
    /** Un réglage de l'ordinateur change en session : gardé, et donné au cœur. */
    fun change(f: (fr.leslignesclaires.kybernow.model.HostSettings) -> fr.leslignesclaires.kybernow.model.HostSettings) {}
    /** « Micro » allumé ou coupé (barre, raccourci V) ; refusé par l'ordinateur : la raison en avis. */
    fun setMicrophone(on: Boolean) {}
    /** « Couper le son ici » : l'appareil se tait, l'ordinateur continue. */
    fun setSilent(on: Boolean) {}
    /** « Réessayer », pendant une coupure : une nouvelle session, tout de suite. */
    fun tryAgain() {}
    /** « Alléger l'image » : 1920 × 1080 à 60 Hz, pour cette session seulement. */
    fun lighten() {}
    /** Réveiller un autre ordinateur, sans quitter celui-ci. */
    fun wakeOther(id: String) {}
    /** « Vibrations » : celles des jeux, sur toutes les manettes. */
    fun setVibrates(on: Boolean) {}
    /** « Stylet » : bascule entre « Pression » et « Souris » (tuile, raccourci P) ; retenu pour l'ordinateur. */
    fun togglePen() {}
    /** « Passer en HEVC » du bandeau PyroWave : l'image repart en HEVC, pour cette session seulement. */
    fun switchToHevc() {}
    /** « Refaire le test » du profil Auto : le panneau du test s'ouvre après la session. */
    fun retestAuto() {}
    /** Ce que les jeux voient de chaque manette et ce qui marche, d'après le cœur ([fr.leslignesclaires.kybernow.model.PadChoice]). */
    fun padChoice(): String? = null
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
fun SessionOverlay(ui: SessionUi, handle: () -> androidx.compose.ui.geometry.Rect? = { null }) {
    val ended by ui.state.ended.collectAsState()
    val role by ui.state.shareRole.collectAsState()
    val covered = fr.leslignesclaires.kybernow.session.bar.asked(ui)
    pyroWatch(ui)
    networkWatch(ui)
    // Rien à montrer : rien de composé non plus. L'image a l'écran pour elle, aucune mesure ne fait travailler l'interface.
    if (!ui.overlaid) return
    // Les réglages prennent tout l'écran : rien n'est composé dessous. Les avis passent devant : une demande a peu de temps pour être lue.
    if (ui.settingsOpen) return SettingsOver(ui)
    SessionFrame(ui) {
        Box(Modifier.fillMaxSize()) {
            // Sous la liste des raccourcis ouverte, rien ne s'atteint (lecteur d'écran compris) : elle garde la main.
            Box(Modifier.fillMaxSize().then(if (ui.shortcutsOpen) Modifier.clearAndSetSemantics { } else Modifier)) {
                // La manette sous tout le reste. Un invité sans les manettes n'en a pas : rien de ce qu'il toucherait ne partirait.
                if (!ui.tv && ui.padShown && (!ui.guest || role.pads) && ui.passageDone && !ui.leaving && ended?.error == null) OnScreenPadLayer(ui)
                Witnesses(ui)
                if (ui.pinned) Pinned(ui, Modifier.align(Alignment.BottomEnd))
                // Sous une question, la barre se voit encore, mais la télécommande n'y va plus.
                if (ui.tv) Box(Modifier.fillMaxSize().focusProperties { if (covered) onEnter = { cancelFocusChange() } }.focusGroup()) { TvBoard(ui, covered) } else {
                    if (ui.keyboardOpen) KeyRow(ui, Modifier.align(Alignment.BottomCenter).imePadding())
                    Drawer(ui, handle, hidden = covered)
                }
                if (!covered) Notices(ui, Modifier.align(Alignment.TopCenter))
                ui.console?.let { c ->
                    if (ui.passageDone && ended == null) ConsoleCantDisplay(c, Modifier.align(Alignment.Center))
                    if (ended == null) ConsoleKeyboard(c, !ui.tv, Modifier.align(Alignment.BottomCenter).imePadding())
                }
                // L'avis du début de session, en bas de l'image ; il s'efface sous un menu, le clavier de l'écran ou la liste.
                ui.reminder?.takeIf { !ui.menuOpen && !ui.barOpen && !ui.keyboardOpen && !ui.shortcutsOpen && ui.console?.keyboard == null && ended == null }?.let {
                    ShortcutsReminderCapsule(it, Modifier.align(Alignment.BottomCenter))
                }
                Questions(ui)
            }
            // La liste des raccourcis, par-dessus tout (le tiroir, le menu) : elle garde le clavier et la manette.
            ui.shortcuts?.takeIf { ended == null }?.let { ShortcutsSheet(it, { ui.shortcuts = null }) }
        }
    }
}

/** La page des réglages, et les avis devant. Au toucher, une demande pousse la page : « Reprendre » et le titre restent libres. */
@Composable
private fun SettingsOver(ui: SessionUi) {
    val over = remember { fr.leslignesclaires.kybernow.session.bar.OnPage() }
    SessionFrame(ui) {
        val still = fr.leslignesclaires.kybernow.ui.cristal.LocalReduced.current
        val px by androidx.compose.animation.core.animateIntAsState(if (ui.tv) 0 else over.taken, if (still) androidx.compose.animation.core.snap() else androidx.compose.animation.core.tween(220), label = "place")
        val top = with(androidx.compose.ui.platform.LocalDensity.current) { px.toDp() }
        val ground = fr.leslignesclaires.kybernow.ui.cristal.LocalCristal.current.background
        Box(Modifier.fillMaxSize().background(ground)) {
            Box((if (ui.tv) Modifier.toNotice(ui) else Modifier.padding(top = top).consumeWindowInsets(androidx.compose.foundation.layout.PaddingValues(top = top)))) { ui.settingsPage?.invoke() }
            androidx.compose.runtime.CompositionLocalProvider(fr.leslignesclaires.kybernow.session.bar.LocalOnPage provides over) { Notices(ui, Modifier.align(Alignment.TopCenter)) }
        }
    }
}

/** À la télé, réglages ouverts : arrivée en haut de la page, la flèche du haut passe à l'avis qui attend une réponse. */
@Composable
private fun Modifier.toNotice(ui: SessionUi): Modifier {
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    return onKeyEvent { e ->
        if (!ui.noticeAsks || e.key != Key.DirectionUp || e.type != KeyEventType.KeyDown) return@onKeyEvent false
        if (!focus.moveFocus(androidx.compose.ui.focus.FocusDirection.Up)) runCatching { ui.notice.requestFocus() }
        true
    }
}

/** Le cadre de ce qui se pose sur l'image : toujours sombre, à la teinte de l'ordinateur. */
@Composable
private fun SessionFrame(ui: SessionUi, content: @Composable () -> Unit) = AppFrame(if (ui.tv) fr.leslignesclaires.kybernow.core.FormFactor.TV else fr.leslignesclaires.kybernow.core.FormFactor.PHONE, Appearance.DARK, alwaysDark = true) {
    fr.leslignesclaires.kybernow.ui.cristal.Tinted(fr.leslignesclaires.kybernow.ui.cristal.LocalCristal.current.copy(tint = ui.tint), content)
}

@Composable
internal fun capsuleText(c: Capsule): String = when (c) {
    is Capsule.Reconnecting -> stringResource(R.string.capsule_reconnecting, c.attempt, c.max)
    Capsule.Relaunched -> stringResource(R.string.capsule_relaunched)
    is Capsule.Back -> texts().session("connectionLost.youreBackAfterAS", "n" to "${c.seconds}")
    Capsule.ByRelay -> texts().session("relayNotice.awayFromHomeThePicture")
    is Capsule.Weak -> texts().session("weakNetwork.theNetworkIsSlowingDown")
    Capsule.WhereMenu -> texts().session("arrival.pullTheMenuInFrom")
    Capsule.NextTime -> texts().settings("prochaine")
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
    is Capsule.PathNotice -> c.text
    is Capsule.NearNotice -> c.text
    is Capsule.PyroWaveFallback -> c.text
    is Capsule.UpscaleCut -> c.text
    is Capsule.DecoderFallback -> c.text
    is Capsule.PenNotice -> c.text
    is Capsule.TitleNotice -> c.text
    Capsule.PictureLightened -> fr.leslignesclaires.kybernow.ui.cristal.texts().session("weakNetwork.pictureAt19201080And")
    Capsule.MicNoAccess -> stringResource(R.string.mic_no_access)
}

// MARK: - Téléphone et tablette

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
    var functions by remember { mutableStateOf(false) }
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
        Row(Modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Color(0xFF0B1016)), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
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
                if (!ui.mac) KeyCap(stringResource(R.string.keys_delete)) { ui.actions.key(Sc.DELETE) }
                // Les touches de fonction se déplient à la demande : la rangée reste courte.
                KeyCap("F1–F12", selected = functions) { functions = !functions }
                if (functions) Sc.F.forEachIndexed { i, c -> KeyCap("F${i + 1}") { ui.actions.key(c) } }
                KeyCap("←") { ui.actions.key(Sc.LEFT) }
                KeyCap("↓") { ui.actions.key(Sc.DOWN) }
                KeyCap("↑") { ui.actions.key(Sc.UP) }
                KeyCap("→") { ui.actions.key(Sc.RIGHT) }
                KeyCap(keysDetail(ui)) { ui.actions.shortcut(Shortcut.rowKey(ui.mac)) }
            }
            Command({ ui.actions.openKeyboard(false) }, Modifier.size(44.dp), label = texts().session("clavier.hideTheKeyboard")) { Box(contentAlignment = Alignment.Center) { Sign(KnTokens.Icons.bas, 1.3f, Glass.second) } }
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
    val p = LocalCristal.current
    Command(onClick, modifier, 6.dp, if (selected) p.fill else Glass.middle, selected = selected) {
        Box(Modifier.heightIn(min = 44.dp).widthIn(min = 44.dp).padding(horizontal = 11.dp), contentAlignment = Alignment.Center) { KText(label, KnStyle.body(14.7f, 560), color = if (selected) p.onFill else Glass.text, maxLines = 1, shaded = false) }
    }
}

/** La touche que montrent la tuile « Touches » et la rangée du clavier de l'écran : « Ctrl+Alt+Suppr », « ⌥ ⌘ Échap » face à un Mac. */
@Composable
internal fun keysDetail(ui: SessionUi): String = stringResource(if (ui.mac) R.string.keys_mac_force_quit else R.string.keys_ctrl_alt_del_short)

/** Un message du cœur (« l'ordinateur ne répond plus ») en phrase : majuscule, point final. */
internal fun sentence(m: String): String {
    val t = m.trim()
    if (t.isEmpty()) return t
    val first = t.replaceFirstChar { it.uppercase() }
    return if (first.last() in ".!?…") first else "$first."
}
