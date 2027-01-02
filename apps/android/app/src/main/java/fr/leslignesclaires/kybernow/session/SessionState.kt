package fr.leslignesclaires.kybernow.session

import kotlin.math.roundToInt
import kotlinx.coroutines.flow.combine
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import fr.leslignesclaires.kybernow.core.Titles
import fr.leslignesclaires.kybernow.core.IdleNotice
import fr.leslignesclaires.kybernow.core.IdleEnd
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.LendEnd
import fr.leslignesclaires.kybernow.core.LendNotice
import fr.leslignesclaires.kybernow.core.LendNoticeReason
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.RecordingState
import fr.leslignesclaires.kybernow.core.RelayFailure
import fr.leslignesclaires.kybernow.core.RouteInfo
import fr.leslignesclaires.kybernow.core.SessionListener
import fr.leslignesclaires.kybernow.core.Share
import fr.leslignesclaires.kybernow.core.ShareImage
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.core.ShareState
import fr.leslignesclaires.kybernow.model.KeyboardKeys
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.PadLink
import fr.leslignesclaires.kybernow.model.Mic
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import java.util.concurrent.atomic.AtomicLong

/** Étapes de la session, dans le vocabulaire du cœur. */
enum class Phase { PREPARING, CONNECTING, FIRST_IMAGES, STREAMING, RECONNECTING, ENDING, ENDED }

data class Ended(val error: String?, val displayRestored: Boolean?, val audioRestored: Boolean?, val reportError: String?)

/** Mesures de la dernière seconde (barre, menu, panneau des mesures). */
data class Second(
    val latencyMs: Double?,
    val rttMs: Double?,
    val fps: Int,
    val lostFrames: Int,
    val holes: Int,
    val lostPackets: Int,
    val mbps: Double,
    /** Capture → encodage, encodage, envoi, réseau, décodage, affichage (ms). */
    val chain: DoubleArray?,
    /** L'image de cette seconde est en HDR. */
    val hdr: Boolean = false,
    /** PyroWave : la définition ramenée en place (`Second::lowered` du cœur), nulle sans. */
    val lowered: Lowered? = null,
    /** Le débit visé (`Second::target` du cœur) : la ligne « Débit visé » et le trait de la courbe ; nul sans (invité sur l'image de l'hôte). */
    val target: TargetBitrate? = null,
    /** Images dont la latence a été mesurée (« Mesures » : la part des images montrées). */
    val measured: Int = 0,
    /** Images clés demandées (« Images clés » des pertes). */
    val keyframes: Int = 0,
)

/**
 * Le débit demandé à l'ordinateur pendant la seconde (docs/debit-automatique.md) : [bitrate] et [profile] en bit/s,
 * [reason] le code du cœur (`TargetReason::code` : 0 Auto, 1 baissé, 2 à la main, 3 PyroWave en pause, 4 plafond de
 * l'app, 5 repli, 6 plafond de l'encodeur). Le texte de la ligne est celui du cœur ([fr.leslignesclaires.kybernow.core.Native.targetBitrateText]).
 */
data class TargetBitrate(val bitrate: Long, val profile: Long, val reason: Int) {
    val mbps get() = bitrate / 1_000_000.0

    companion object {
        /** Valeurs 22 à 24 de `onSecond` (−1 sans, ou absentes d'un cœur plus ancien). */
        fun of(values: DoubleArray): TargetBitrate? =
            if (values.size > 24 && values[22] >= 0 && values[24] >= 0) TargetBitrate(values[22].toLong(), values[23].toLong().coerceAtLeast(0), values[24].toInt()) else null
    }
}

/** Une seconde de la courbe « Débit » des Statistiques : le débit reçu et le débit visé (Mbit/s, nul sans). */
data class BitratePoint(val mbps: Double, val target: Double?)

/** La courbe « Débit » : les 30 dernières secondes. */
internal const val HISTORY_SECONDS = 30

/** PyroWave : définition ramenée à [width] × [height] à [refresh] Hz pour tenir dans [mbps] Mbit/s (docs/pyrowave.md). */
data class Lowered(val width: Int, val height: Int, val refresh: Int, val mbps: Int)

/**
 * L'avis d'un changement de droits d'un invité (docs/link-ui.md, « Droits changés »), `R.string.share_notice_…` ;
 * `null` si rien n'a changé. Les deux droits (les manettes, le clavier et la souris) sont indépendants : « Vous
 * pouvez jouer à la manette. », « Les manettes sont reprises. », « Vous avez le clavier et la souris. », « Le
 * clavier et la souris sont repris. » ; plus aucun droit : « Vous regardez de nouveau. » à la place de l'avis de
 * reprise. Une capsule n'a qu'un texte : quand les deux droits changent d'un coup, un droit donné passe avant un
 * droit repris (les manettes remplacées par le clavier et la souris : « Vous avez le clavier et la souris. »), et
 * les manettes avant le clavier et la souris.
 */
@androidx.annotation.StringRes
internal fun shareRightsNotice(before: ShareRole, now: ShareRole): Int? = when {
    now == before -> null
    // Un rôle sans droit n'est que le spectateur : l'invité en avait au moins un.
    !now.plays -> R.string.share_notice_watch
    now.pads && !before.pads -> R.string.share_notice_play
    now.keyboardMouse && !before.keyboardMouse -> R.string.share_notice_keyboard_mouse
    before.pads && !now.pads -> R.string.share_notice_pads_back
    before.keyboardMouse && !now.keyboardMouse -> R.string.share_notice_keyboard_mouse_back
    else -> null
}


/** Une capsule en haut de l'image (jamais une alerte). */
sealed class Capsule {
    data class Reconnecting(val attempt: Int, val max: Int) : Capsule()
    data object Relaunched : Capsule()
    /** L'image est revenue après une coupure de [seconds]. */
    data class Back(val seconds: Int) : Capsule()
    /** À l'arrivée : l'image passe par le relais ; où se trouve le menu, les premières fois. */
    data object ByRelay : Capsule()
    /** « Le réseau ralentit » : le débit est passé de [from] à [to] Mbit/s. */
    data class Weak(val from: Int, val to: Int) : Capsule()
    data object WhereMenu : Capsule()
    data class ModeChanged(val width: Int, val height: Int, val back: Boolean) : Capsule()
    data class Fallback(val level: Int, val mbps: Int) : Capsule()
    data class Adapting(val width: Int, val height: Int) : Capsule()
    data class AdaptFailed(val error: String) : Capsule()
    data class GamepadConnected(val name: String, val slot: Int, val motors: Int) : Capsule()
    /** Invité : ses droits ont changé (« Vous pouvez jouer à la manette. ») ; [text] : le texte, `R.string.share_notice_…`. */
    data class ShareRights(@androidx.annotation.StringRes val text: Int) : Capsule()
    /** Invité : la Station a ajusté son image (« Image allégée pour suivre. ») ; [text] : l'avis tel que le cœur l'écrit. */
    data class ShareNotice(val text: String) : Capsule()
    /** Caméra de l'appareil : un refus ou un problème (le texte du cœur). */
    data class CameraNotice(val text: String) : Capsule()
    /** « Alléger l'image » est fait. */
    data object PictureLightened : Capsule()
    /** Un réglage vient de changer, qui vaut « À partir de la prochaine connexion ». */
    data object NextTime : Capsule()
    /** Hôte : un invité demande à rejoindre par le relais (« Léa demande à rejoindre »), à accepter ou à refuser dans le panneau. */
    data class ShareRequest(val name: String) : Capsule()
    /** Emprunt : le préavis de 2 min (« Fin du prêt dans 2 min : sauvegardez votre partie. ») ; [text] : celui du cœur. */
    data class LendNotice(val text: String) : Capsule()
    /**
     * Hôte : un ami veut emprunter l'ordinateur (« Léa veut emprunter l'ordinateur. »), à accepter ou à refuser dans le
     * panneau du prêt ; [slot] : la demande vient de son créneau (« Créneau de Léa : l'ordinateur lui est prêté dans 2 min. »).
     */
    data class LendRequest(val name: String, val slot: Boolean = false, val id: String = "") : Capsule()
    /** Hôte : un avis du prêt écrit par le cœur (« Créneau de Léa : l'ordinateur lui est prêté dans 2 min. »). */
    data class LendHostNotice(val text: String) : Capsule()
    /** « Manettes indisponibles sur cet ordinateur. » (icône de manette), une fois par session : voir [PadsNotice]. */
    data object PadsUnavailable : Capsule()
    /** « L'ordinateur n'a pas pu passer en HDR : image en SDR. » ; [text] : celui du cœur (vide : celui de l'app). */
    data class HdrRefused(val text: String) : Capsule()
    /** PyroWave : la définition ramenée, le texte du cœur (docs/link-ui.md, « PyroWave »). */
    data class ResolutionLowered(val text: String) : Capsule()
    /** PyroWave n'a pas pu démarrer sur l'appareil : « Image en HEVC : PyroWave n'a pas pu démarrer sur cet appareil. » (le cœur). */
    data class PyroWaveFallback(val text: String) : Capsule()
    /** L'agrandissement de l'image s'est coupé tout seul (le texte du cœur), une fois par session. */
    data class UpscaleCut(val text: String) : Capsule()
    /** Le décodeur de l'appareil n'affichait rien : l'image est revenue autrement (« Image en H.264 : … »). */
    data class DecoderFallback(val text: String) : Capsule()
    /**
     * Enregistrement de la session : l'avis bref du cœur (« Enregistrement lancé sur l'ordinateur. », « {nom} enregistre
     * la session. »), ou le texte d'un refus (« PyroWave et AV1 ne s'enregistrent pas… », « L'enregistrement est coupé
     * sur cet ordinateur… »), tel quel.
     */
    data class RecordingNotice(val text: String) : Capsule()
    /** Profil Auto : « Le test se fera à la fin de la session. » (« Refaire le test », ou Auto choisi sans test, en session). */
    data object AutoTestLater : Capsule()
    /**
     * Micro (docs/link-ui.md, « Micro »), le texte du cœur tel quel : « Micro envoyé à {nom}. » à l'allumage par
     * l'utilisateur, ou, au toucher de « Micro » estompé, la raison du refus de l'ordinateur.
     */
    data class MicNotice(val text: String) : Capsule()
    /** Le chemin de l'image a changé (connexion directe), le texte du cœur tel quel. */
    data class PathNotice(val text: String) : Capsule()
    /** Une session demandée à un autre appareil n'est pas passée, ou son accord est gardé. */
    data class NearNotice(val text: String) : Capsule()
    /** « KyberNow Link n'a pas accès au micro. Autorisez-le dans les Réglages. » (autorisation refusée). */
    data object MicNoAccess : Capsule()
    /** Le raccourci Ctrl+Alt+Maj+P : « Stylet : souris » / « Stylet : pression », le texte du cœur tel quel. */
    data class PenNotice(val text: String) : Capsule()
    /** Le titre choisi à l'accueil : où il en est, ou pourquoi il ne s'ouvre pas ([problem]) ; le texte du cœur tel quel. */
    data class TitleNotice(val text: String, val problem: Boolean) : Capsule()
}

/**
 * L'avis des manettes indisponibles (docs/link-ui.md, « Manettes indisponibles ») : [unavailable] quand l'ordinateur ne
 * crée pas les manettes de l'appareil (jamais pour un invité ni un ami qui emprunte). Une fois par session, à l'arrivée
 * de l'image si une manette est branchée, sinon quand la première se branche.
 */
internal class PadsNotice(private val unavailable: Boolean) {
    private var shown = false

    /** L'image est là ([streaming]) avec [pads] manettes branchées : vrai s'il faut montrer l'avis maintenant. */
    fun due(streaming: Boolean, pads: Int): Boolean {
        if (!unavailable || shown || !streaming || pads <= 0) return false
        shown = true
        return true
    }
}

data class DisplayInfo(val id: Int, val width: Int, val height: Int)

data class PointerState(val visible: Boolean, val x: Double, val y: Double, val remoteHidden: Boolean, val shownAt: Long)

/**
 * Ce que le cœur dit de la session, rangé pour l'interface. Les rappels
 * arrivent des fils du cœur : tout passe par des `StateFlow` (lecture sûre
 * de tout fil) ou est remonté sur le fil principal.
 */
class SessionState(private val context: Context, private val gamepads: Gamepads) : SessionListener {
    private val main = Handler(Looper.getMainLooper())
    /** Les manettes branchées, à leur place de joueur. */
    val pads get() = shownPads ?: gamepads.pads
    /** Vitrine seulement : des manettes inventées. */
    var shownPads: MutableStateFlow<List<fr.leslignesclaires.kybernow.model.Gamepad>>? = null

    val phase = MutableStateFlow(Phase.PREPARING)
    /**
     * Dernier recours de la connexion : le cœur redémarre la Station (l'image ne venait pas) ;
     * l'écran de connexion le dit jusqu'au prochain changement d'étape.
     */
    val stationRestarting = MutableStateFlow(false)
    val ended = MutableStateFlow<Ended?>(null)
    val second = MutableStateFlow<Second?>(null)
    val capsule = MutableStateFlow<Capsule?>(null)
    /** « Agrandir l'image à la taille de l'écran » en session ; nul : pas proposé (téléviseur, puce qui ne sait pas, invité). */
    val upscale = MutableStateFlow<fr.leslignesclaires.kybernow.model.Upscaling.View?>(null)
    /** Lit [upscale] dans la session, chaque seconde et après chaque changement ; posé par l'activité. */
    @Volatile var readUpscale: (() -> fr.leslignesclaires.kybernow.model.Upscaling.View?)? = null
    val restoreOffer = MutableStateFlow<Pair<Int, Int>?>(null)
    val display = MutableStateFlow<DisplayInfo?>(null)
    val displays = MutableStateFlow<List<DisplayInfo>>(emptyList())
    val mode = MutableStateFlow<Triple<Int, Int, Int>?>(null)
    /** La session passe par un écran virtuel : pas de choix d'écran (vrai tant que le cœur ne l'a pas dit). */
    val virtualDisplay = MutableStateFlow(true)
    val videoSize = MutableStateFlow<Pair<Int, Int>?>(null)
    val decoder = MutableStateFlow<String?>(null)
    val audioOutput = MutableStateFlow<Pair<Int, Double>?>(null)
    val gameFullscreen = MutableStateFlow(false)
    /** Micro de l'appareil : ce que dit le cœur (`onMicrophone`) ; coupé tant qu'il n'a rien dit. */
    val mic = MutableStateFlow(Mic())
    /** HDR : l'image en cours est en HDR (le cœur le dit à chaque démarrage de l'image). */
    val hdr = MutableStateFlow(false)
    /** PyroWave : le texte de la définition ramenée en place (avis du cœur), nul sans ; repris par le bandeau du début. */
    val lowered = MutableStateFlow<String?>(null)
    /** Les 30 dernières secondes du débit et du débit visé : la courbe « Débit » des Statistiques. */
    val bitrateHistory = MutableStateFlow<List<BitratePoint>>(emptyList())
    /** Les mesures des [HISTORY_SECONDS] dernières secondes (Statistiques : courbe de la latence, « Pertes · 30 s »). */
    val history = MutableStateFlow<List<Second>>(emptyList())
    /** Images et paquets perdus depuis le début de la session (« Session : 12 images, 40 paquets »). */
    val totals = MutableStateFlow(0 to 0)
    /** PyroWave : le réseau sature depuis 5 s (avis du cœur, une fois par session) ; le bandeau « Le réseau sature ». */
    val strained = MutableStateFlow(false)
    val pointer = MutableStateFlow(PointerState(false, 0.0, 0.0, false, 0))
    val pointerShape = MutableStateFlow<Pair<Bitmap, Pair<Int, Int>>?>(null)
    /** La combinaison s'est formée : ouvrir le menu. */
    var onCombo: (() -> Unit)? = null
    /** Le clavier de l'écran à ouvrir avec ces touches, à refermer (nul), sur le fil principal (docs/clavier-automatique.md). */
    var onKeyboard: ((KeyboardKeys?) -> Unit)? = null
    /** L'encodeur de l'ordinateur a refusé l'image : le plafond (Mbit/s par écran) à garder, sur le fil principal. */
    var onEncoderCeiling: ((Int) -> Unit)? = null
    /** Les entrées ont rejoint l'ordinateur : rebrancher les manettes. */
    var onInputConnected: (() -> Unit)? = null
    /** Les vibrations de la session : fermées en arrière-plan, sans le focus et à la fin. */
    val rumbleGate = fr.leslignesclaires.kybernow.model.RumbleGate(gamepads::stopRumble)
    /** Premier instant d'image, pour le passage et la durée de la session. */
    val firstImageAt = AtomicLong(0)
    /** Une image a vraiment été montrée (mesures de la seconde) : `STREAMING` dit seulement que l'ordinateur en envoie. */
    @Volatile private var imageSeen = false
    /** L'ordinateur est joint et son image attendue : une fin ici vient de l'image (un décodeur qui ne montre rien, surtout). */
    @Volatile var awaitingImage = false

    // KyberNow Share (docs/kybernow-share.md).
    /** Hôte : le partage ouvert et ses invités (le signe de vie de la session le tient à jour) ; nul sans partage. */
    val share = MutableStateFlow<ShareState?>(null)
    /** Invité : ce que son rôle lui permet, tel que la Station le dit (au départ, puis à chaque changement). */
    val shareRole = MutableStateFlow(ShareRole.SPECTATOR)
    /**
     * Par où passe la session (docs/relais.md) : au début, puis quand le chemin change ; nul avant la première annonce
     * du cœur. [RouteInfo.viaRelay] : la puce « Par le relais » ; [RouteInfo.transport] : la ligne « Chemin » des
     * statistiques et celle de la « Dernière session ».
     */
    val route = MutableStateFlow<RouteInfo?>(null)
    /** La connexion directe : son code et sa phrase, celle du cœur (`{n}` : l'ordinateur) ; nul sur le réseau, ou avec une Station d'avant. */
    val direct = MutableStateFlow<Pair<Int, String>?>(null)

    // Caméra de l'appareil (docs/webcam.md).
    /** L'ordinateur propose la caméra pour cette image : « Caméra » dans la barre. */
    val cameraOffered = MutableStateFlow(false)
    /** 0 éteinte, 1 allumage en cours, 2 envoyée (voyant), 3 en pause (app en arrière-plan). */
    val cameraState = MutableStateFlow(0)
    /**
     * Invité : la « Qualité de l'image » qu'il a choisie (celle de « Rejoindre », puis celle de la barre). L'image
     * qu'il reçoit est [shareImage] : la Station tranche, « Auto » aussi.
     */
    val shareQuality = MutableStateFlow(ShareQuality.AUTO)
    /**
     * Invité : l'image reçue (au départ, puis à chaque changement du signe de vie ou de la réponse de qualité) ;
     * nulle tant que la Station n'en a rien dit. Son libellé (« 1080p · 60 Hz ») n'existe que si la taille est
     * connue : sans lui, l'interface ne montre aucune qualité reçue.
     */
    val shareImage = MutableStateFlow<ShareImage?>(null)
    /** Qui regarde (droit « Regarder » d'un compte) : l'écran regardé (`sessionWatchDisplay`, il suit aussi le choix d'un autre spectateur) ; 0 inconnu. */
    val watchDisplay = MutableStateFlow(0)
    /** Le libellé du cœur d'une image reçue ; les essais sans bibliothèque native en donnent un. */
    internal var imageLabel: (String) -> String? = Share::imageLabel
    /** Le code du partage tel qu'on l'affiche (« 123 456 », le cœur) ; les essais sans bibliothèque native en donnent un. */
    internal var codeFormat: (String) -> String = Share::formatCode
    /**
     * Invité : le texte de la fin du partage (« Léa a arrêté le partage. »), tel que le cœur l'écrit ; il est aussi
     * `Ended.error`, que l'écran de fin montre sans y toucher (le nom de l'hôte n'a pas à changer de casse).
     */
    @Volatile var shareEndText: String? = null
    /** « Vous êtes toujours là ? » (docs/sessions-inactives.md) : l'avis en cours, redit à chaque signe de vie ; et la fin, faute de réponse. */
    val idle = MutableStateFlow<IdleNotice?>(null)
    @Volatile var idleEnd: IdleEnd? = null
    /** La personne vient-elle d'être prévenue de cet avis ? L'activité répond, à chaque fois. */
    @Volatile var onIdleNotice: ((IdleNotice?) -> Unit)? = null

    /**
     * Le nom de l'ordinateur (pour un invité, celui de l'ordinateur du partage), pour les refus du relais : « {nom} n'est
     * pas joignable… » (docs/link-ui.md, « Hors de chez vous »).
     */
    @Volatile var computerName: String = ""
    /** Le titre choisi à l'accueil, ouvert avec la session. */
    @Volatile var titleName: String? = null
    private var titleSaid = ""
    /**
     * Par le relais, la session a fini faute de joindre l'ordinateur (`onRelayError`, juste avant la fin) : le code du
     * cœur, et son texte. La fin le dit avec le nom de l'ordinateur ([relayEndText]), choisi par le code.
     */
    @Volatile private var relayEnd: Pair<RelayFailure, String>? = null

    // Prêt de l'ordinateur (docs/pret.md).
    /** Hôte : la vue du prêt (le signe de vie de la session la tient à jour) ; nulle tant qu'il n'y a rien à dire. */
    val lend = MutableStateFlow<LendView?>(null)
    /** Emprunt : le préavis de 2 min en cours (« Encore 2 min » dans la barre) ; nul sans préavis. */
    val lendNotice = MutableStateFlow<LendNotice?>(null)
    /**
     * Emprunt : la fin du prêt (`onLendEnd`, juste avant la fin) ; nulle si la session a fini autrement (réseau perdu,
     * Kyber coupé) : l'ami peut alors revenir pendant 15 min (« Revenir »).
     */
    @Volatile var lendEnd: LendEnd? = null
    @Volatile private var lendEndText: String? = null
    /** Le texte d'un préavis chez l'hôte (le cœur) ; les essais sans bibliothèque native en donnent un. */
    internal var lendNoticeText: (LendNotice, String) -> String? = { n, name -> Native.lendNoticeText(n.json().toString(), name) }

    // Enregistrement de la session (docs/enregistrement.md).
    /**
     * L'enregistrement tel que le dit le signe de vie (hôte comme invité) ; nul tant que la Station n'en a rien dit, et
     * toujours pour une Station qui n'enregistre pas (ni bouton, ni pastille, ni tuile).
     */
    val recording = MutableStateFlow<RecordingState?>(null)
    /** Quelqu'un demande à rejoindre ou à emprunter : l'identifiant de sa demande (Toc toc). */
    @Volatile var onRequest: ((String) -> Unit)? = null
    /** L'horloge du temps de l'enregistrement (ms, monotone) ; les essais en donnent une. */
    internal var clockMs: () -> Long = { android.os.SystemClock.elapsedRealtime() }

    /**
     * Le texte de la fin par le relais ; nul si la session n'a pas fini ainsi. Ordinateur éteint ou accès coupé : le texte
     * avec le nom de l'ordinateur, choisi par le code. Le reste (code 30 : relais muet, mais aussi le refus d'un relais à
     * appareils approuvés, avec le code de l'appareil) : le texte du cœur tel quel, que le code seul ne redonne pas.
     */
    internal fun relayEndText(): String? = relayEnd?.let { (failure, text) ->
        val named = failure == RelayFailure.STATION_OFFLINE || failure == RelayFailure.ACCESS_OFF
        if (named || text.isBlank()) Core.relayErrorText(failure.code, computerName)?.takeIf { it.isNotBlank() } ?: text else text
    }

    private var capsuleClear: Runnable? = null

    /** Depuis quand l'image est coupée ; 0 : elle ne l'est pas. */
    @Volatile private var cutAt = 0L
    /** La liaison est coupée, et l'image pas encore revenue. */
    val cut get() = cutAt != 0L
    /** L'ordinateur a refait l'écran de la session (vrai), ou l'a refusé. Sur le fil principal. */
    @Volatile var onAdapted: ((Boolean) -> Unit)? = null

    /** L'avis suivant : une demande à laquelle on n'a pas répondu garde sa place, et reprend la sienne après une coupure. */
    private var waiting: Pair<Capsule, Long>? = null
    private fun asks(c: Capsule?) = c is Capsule.LendRequest || c is Capsule.ShareRequest

    fun show(c: Capsule, ms: Long = 4000) = main.post {
        val now = capsule.value
        // « Alléger l'image » a déjà dit la nouvelle taille.
        if (now == Capsule.PictureLightened && (c is Capsule.Adapting || c is Capsule.ModeChanged)) return@post
        when {
            // La liaison est coupée : sa question, « Se déconnecter » et la manette restent. L'avis passe une fois l'image revenue ;
            // sauf l'ordinateur qui refait son écran : il répond de nouveau.
            now is Capsule.Reconnecting && c !is Capsule.Reconnecting && c !is Capsule.Back && c !is Capsule.Adapting -> { if (asks(c) || !asks(waiting?.first)) waiting = c to ms; return@post }
            !asks(now) -> {}
            c is Capsule.Reconnecting -> waiting = now!! to if (now is Capsule.LendRequest) lendLeft(now.id) else SHARE_ASK_MS
            else -> { if (!asks(waiting?.first)) waiting = c to ms; return@post }
        }
        put(c, ms)
    }

    /** L'avis s'en va : répondu, fermé ou échu. Celui qui attendait prend sa place, s'il a encore un sens. */
    fun dismiss() {
        capsule.value = null
        val (c, ms) = waiting ?: return
        waiting = null
        val left = if (c is Capsule.LendRequest) lendLeft(c.id) else ms
        val stands = left > 0 && when (c) {
            is Capsule.LendRequest -> lend.value?.requests.orEmpty().any { it.id == c.id }
            is Capsule.ShareRequest -> share.value?.requests.orEmpty().any { it.name == c.name }
            else -> true
        }
        if (stands) put(c, left)
    }

    private fun put(c: Capsule, ms: Long) {
        capsule.value = c
        capsuleClear?.let(main::removeCallbacks)
        if (ms > 0) {
            val r = Runnable { if (capsule.value == c) dismiss() }
            capsuleClear = r
            main.postDelayed(r, ms)
        }
    }

    override fun onStatus(kind: Int, attempt: Int, max: Int, error: String?, hasReport: Boolean, displayRestored: Boolean, audioRestored: Boolean, reportError: String?) {
        val p = Phase.entries[kind.coerceIn(0, 6)]
        // L'avis du redémarrage suit un état « connexion » : seul l'état suivant le clôt.
        stationRestarting.value = false
        if (p < Phase.ENDING) awaitingImage = p == Phase.FIRST_IMAGES
        phase.value = p
        when (p) {
            Phase.RECONNECTING -> { if (cutAt == 0L) cutAt = clockMs(); show(Capsule.Reconnecting(attempt, max), 0) }
            Phase.STREAMING -> {
                firstImageAt.compareAndSet(0, System.currentTimeMillis())
                if (cutAt != 0L) { show(Capsule.Back(((clockMs() - cutAt + 500) / 1000).toInt().coerceAtLeast(1))); cutAt = 0 }
            }
            // Le flux repart sans avoir rien montré (décodeur muet) : s'il finit là, « La connexion a échoué ».
            Phase.FIRST_IMAGES -> if (!imageSeen) firstImageAt.set(0)
            // Fin par le relais (accès coupé dans Admin, ordinateur éteint ou en veille) : ce texte, avec le nom de l'ordinateur,
            // à la place de celui du cœur (qui n'a pas le nom d'une session de l'app).
            // Fin d'un prêt : le texte du cœur (« {hôte} a repris l'ordinateur. ») ; l'ordinateur rendu (depuis l'app ou le
            // lanceur) : « Vous avez rendu l'ordinateur. » sur la carte de fin, sans l'erreur de la session.
            Phase.ENDED -> {
                val core = lendEndText?.takeIf { it.isNotBlank() }
                val text = when (lendEnd) {
                    LendEnd.LEFT -> core ?: context.getString(R.string.lend_end_left)
                    LendEnd.STOPPED -> core ?: relayEndText() ?: error ?: context.getString(R.string.lend_end_stopped)
                    else -> core ?: relayEndText() ?: error
                }
                ended.value = Ended(text, if (hasReport) displayRestored else null, if (hasReport) audioRestored else null, reportError)
            }
            else -> {}
        }
    }

    override fun onDisplay(id: Int, width: Int, height: Int) {
        display.value = DisplayInfo(id, width, height)
    }

    override fun onDisplays(json: String) {
        displays.value = runCatching {
            val a = JSONArray(json)
            (0 until a.length()).map { a.getJSONObject(it).let { o -> DisplayInfo(o.getInt("id"), o.getInt("width"), o.getInt("height")) } }
        }.getOrDefault(emptyList())
    }

    override fun onMode(width: Int, height: Int, refresh: Int, virtualDisplay: Boolean) {
        mode.value = Triple(width, height, refresh)
        this.virtualDisplay.value = virtualDisplay
    }

    /** Les temps de la manette ([PadTimes]) : lus par les Statistiques, écrits au journal toutes les 30 secondes. */
    val padTimes = PadTimes()
    val padLatency = MutableStateFlow<PadLatency?>(null)
    /** Ce que l'activité ajoute à la ligne du journal : liaison de la manette, réseau, verrou Wi-Fi. */
    @Volatile var padContext: () -> String = { "" }
    val padLink = MutableStateFlow<PadLink?>(null)
    /** Le réglage choisi dans « Essai », dans un APK d'essai seulement ([PadTrial]). */
    val trial = MutableStateFlow<PadTrial?>(null)
    private var padSeconds = 0

    /** Les Statistiques sont ouvertes : sans elles, les temps de la manette ne se calculent que pour le journal. */
    @Volatile var statsShown: () -> Boolean = { false }

    private fun onPadSecond() {
        val shown = statsShown()
        val log = ++padSeconds % 30 == 0
        if (!shown && !log) return
        val t = padTimes.last()
        padLatency.value = t
        if (t == null) return
        // La liaison se lit à l'ouverture des Statistiques, puis avec chaque ligne du journal.
        if (!log && padLink.value != null) return
        val context = padContext()
        if (log) android.util.Log.i("KyberNow", "manette : ${padLine(t)}$context")
    }

    override fun onSecond(values: DoubleArray) {
        onPadSecond()
        upscale.value = readUpscale?.invoke()
        val chain = if (values[10] > 0.5) values.copyOfRange(11, 17) else null
        second.value = Second(
            latencyMs = values[0].takeIf { it >= 0 },
            rttMs = values[1].takeIf { it >= 0 },
            fps = values[2].toInt(),
            lostFrames = values[5].toInt(),
            holes = values[6].toInt(),
            lostPackets = values[8].toInt(),
            mbps = values[9] * 8 / 1_000_000,
            chain = chain,
            hdr = values.size > 17 && values[17] > 0.5,
            lowered = if (values.size > 21 && values[18] > 0) Lowered(values[18].toInt(), values[19].toInt(), values[20].toInt(), values[21].toInt()) else null,
            target = TargetBitrate.of(values),
            measured = values[3].toInt(),
            keyframes = values[7].toInt(),
        ).also { s ->
            if (s.fps > 0) imageSeen = true
            bitrateHistory.value = (bitrateHistory.value + BitratePoint(s.mbps, s.target?.mbps)).takeLast(HISTORY_SECONDS)
            history.value = (history.value + s).takeLast(HISTORY_SECONDS)
            totals.value = totals.value.let { (f, p) -> (f + s.lostFrames) to (p + s.lostPackets) }
            s.target?.let { profileBitrate = it.profile; weak(it) }
        }
    }

    /** « Le réseau ralentit » se dit dans cette session (hôte, pas PyroWave, qui a son propre avis). */
    var saysWeak = false
    private var weakSince = 0L
    private var weakSaid = -600_000L

    /** Le débit est tombé sous les deux tiers de celui voulu depuis trois secondes : un avis, une fois toutes les dix minutes au plus. */
    private fun weak(t: TargetBitrate) {
        if (!saysWeak || t.bitrate <= 0 || decoder.value?.startsWith("PyroWave") == true) return
        val now = clockMs()
        if (t.bitrate * 3 >= t.profile * 2) { weakSince = 0; return }
        if (weakSince == 0L) weakSince = now
        if (now - weakSince < 3000 || now - weakSaid < 600_000) return
        weakSaid = now
        show(Capsule.Weak((t.profile / 1_000_000.0).roundToInt(), (t.bitrate / 1_000_000.0).roundToInt()), 9000)
    }

    /** Ce que la session montre menu fermé, en haut à gauche : enregistrement, caméra. Le micro est dans [SessionUi]. */
    val witness = combine(recording, cameraState) { r, c -> r?.active == true || c == 2 }

    /**
     * Le débit de la session tel que le cœur l'a demandé pour ses réglages (`Second::target`, débit du profil en bit/s,
     * avant les baisses du débit automatique) : celui que garde la dernière session (Statistiques). 0 : pas encore dit.
     */
    @Volatile var profileBitrate: Long = 0
        private set

    override fun onNotice(kind: Int, width: Int, height: Int, back: Boolean, level: Int, mbps: Int, hasMode: Boolean, error: String?) {
        when (kind) {
            SessionListener.NOTICE_STATION_RESTARTING -> stationRestarting.value = true
            0 -> show(Capsule.Relaunched)
            1 -> { main.post { onAdapted?.invoke(true) }; show(Capsule.ModeChanged(width, height, back)) }
            2 -> show(Capsule.Fallback(level, mbps), 6000)
            3 -> show(Capsule.Adapting(width, height))
            4 -> main.post { onAdapted?.invoke(true); if (capsule.value is Capsule.Adapting) dismiss() }
            5 -> { main.post { onAdapted?.invoke(false) }; show(Capsule.AdaptFailed(error ?: ""), 6000) }
            6 -> restoreOffer.value = if (hasMode) width to height else null
            SessionListener.NOTICE_HDR_REFUSED -> show(Capsule.HdrRefused(error ?: ""), 6000)
            // PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. » (le texte du cœur) ; revenue : rien à dire.
            SessionListener.NOTICE_RESOLUTION_LOWERED -> {
                lowered.value = if (hasMode) error else null
                if (hasMode) show(Capsule.ResolutionLowered(error ?: ""), 8000)
                else main.post { if (capsule.value is Capsule.ResolutionLowered) dismiss() }
            }
            // PyroWave : « Le réseau sature », avec « Passer en HEVC » (docs/debit-automatique.md).
            SessionListener.NOTICE_PYROWAVE_STRAINED -> strained.value = true
            // Le décodeur de l'appareil n'affichait rien : ce qui a changé pour lui, avec la première image.
            SessionListener.NOTICE_DECODER_FALLBACK -> if (!error.isNullOrBlank()) show(Capsule.DecoderFallback(error), 6000)
            // Le plafond de l'encodeur de cet ordinateur, gardé pour les sessions suivantes ; rien à l'écran.
            SessionListener.NOTICE_ENCODER_CEILING -> if (mbps > 0) main.post { onEncoderCeiling?.invoke(mbps) }
        }
    }

    override fun onGameFullscreen(game: Boolean) {
        gameFullscreen.value = game
    }

    override fun onHdr(hdr: Boolean) {
        this.hdr.value = hdr
    }

    override fun onInputConnected() {
        main.post { onInputConnected?.invoke() }
    }

    override fun onVideoSize(width: Int, height: Int) {
        videoSize.value = width to height
    }

    override fun onDecoder(name: String) {
        decoder.value = name
    }

    override fun onAudioOutput(channels: Int, bufferMs: Double) {
        audioOutput.value = channels to bufferMs
    }

    @Volatile private var rumbleSeen = false

    override fun onRumble(pad: Int, large: Int, small: Int, durationMs: Int) {
        if (!rumbleSeen) {
            rumbleSeen = true
            android.util.Log.i("KyberNow", "vibrations : première reçue de l'ordinateur (rang $pad, $large/$small, $durationMs ms)")
        }
        val p = gamepads.pads.value.firstOrNull { it.slot == pad } ?: run {
            android.util.Log.w("KyberNow", "vibrations : aucune manette au rang $pad")
            return
        }
        rumbleGate.pass {
            if (!p.onScreen) padTimes.rumbleAsked()
            gamepads.rumble(p.deviceId, large, small, durationMs)
        }
    }

    /** Capteurs et lumière des manettes (docs/dualsense.md) : posé par l'activité, qui tient la session. */
    @Volatile var padExtras: fr.leslignesclaires.kybernow.model.PadExtras? = null

    override fun onPadLight(pad: Int, color: Int) {
        val p = gamepads.pads.value.firstOrNull { it.slot == pad && !it.onScreen } ?: return
        padExtras?.light(p.deviceId, color)
    }

    override fun onPadMotion(pad: Int, wanted: Boolean) {
        val p = gamepads.pads.value.firstOrNull { it.slot == pad && !it.onScreen } ?: return
        padExtras?.wanted(p.deviceId, wanted)
    }

    override fun onKeyboard(keys: String) {
        main.post { onKeyboard?.invoke(KeyboardKeys.parse(keys)) }
    }

    override fun onCombo(pad: Int) {
        main.post { onCombo?.invoke() }
    }

    // MARK: - KyberNow Share

    override fun onGuests(json: String?) {
        val now = ShareState.parse(json, codeFormat, imageLabel)
        val known = share.value?.requests.orEmpty().map { it.id }
        share.value = now
        // Une nouvelle demande venue par le relais : son prénom dans une capsule (« Léa demande à rejoindre »), le temps de
        // rouvrir la barre et d'y répondre ; le panneau et la pastille « 1 demande » la montrent ensuite.
        now?.requests?.filter { it.id !in known }?.forEach { onRequest?.invoke(it.id) }
        now?.requests?.firstOrNull { it.id !in known }?.let { show(Capsule.ShareRequest(it.name), SHARE_ASK_MS) }
    }

    override fun onRoute(json: String) {
        RouteInfo.parse(json)?.let { route.value = it }
    }

    override fun onDirect(state: Int, text: String) {
        direct.value = state to text
    }

    override fun onDirectNotice(text: String) {
        if (text.isNotBlank()) show(Capsule.PathNotice(text))
    }

    override fun onCameraOffer(offered: Boolean) {
        cameraOffered.value = offered
    }

    override fun onRelayError(code: Int, text: String) {
        RelayFailure.of(code)?.let { relayEnd = it to text }
    }

    override fun onShareRole(role: Int, previous: Int) {
        val now = ShareRole.of(role)
        shareRole.value = now
        if (previous < 0) return
        shareRightsNotice(ShareRole.of(previous), now)?.let { show(Capsule.ShareRights(it)) }
    }

    override fun onShareImage(imageJson: String, previousJson: String?, notice: String?) {
        ShareImage.parse(imageJson, imageLabel)?.let { shareImage.value = it }
        // L'avis (« Image allégée pour suivre. ») se montre comme celui d'un changement de droits ; le cœur le tait quand il n'y a rien à dire.
        if (!notice.isNullOrBlank()) show(Capsule.ShareNotice(notice))
    }

    override fun onIdle(json: String?) {
        val n = IdleNotice.parse(json)
        idle.value = n
        onIdleNotice?.invoke(n)
    }

    /** Écran en plus : pourquoi l'ordinateur y a mis fin ; nul s'il n'a rien dit. */
    @Volatile var nearEnd: String? = null
        private set

    override fun onNearEnd(end: String) { nearEnd = end }

    // La session passe d'un appareil à l'autre (docs/envoyer.md).
    /** Celle d'un autre appareil vient ici, et n'est pas encore à celui-ci. */
    @Volatile var arriving = false
    /** Elle n'est pas venue : pourquoi, à montrer. */
    @Volatile var notPassed: String? = null
        private set
    /** Elle continue sur cet appareil ; dit avant la fin. */
    @Volatile var moved: String? = null
        private set

    override fun onPassage(step: Int, text: String?) {
        if (step == 0) return
        arriving = false
        if (step == 2) notPassed = text.orEmpty()
    }

    override fun onMoved(json: String) {
        moved = runCatching { org.json.JSONObject(json).getJSONObject("to") }.getOrNull()?.let(fr.leslignesclaires.kybernow.core.NearWho::of)?.label.orEmpty()
        main.post { onLeaving?.invoke() }
    }
    /** La session part ailleurs, et son image est encore là : à copier maintenant. Sur le fil principal. */
    var onLeaving: (() -> Unit)? = null

    override fun onIdleEnd(json: String) {
        idleEnd = IdleEnd.parse(json)
        idle.value = null
        android.util.Log.i("KyberNow", "session : fermée faute d'activité")
    }

    override fun onShareEnd(end: Int, text: String) {
        // Le texte arrive aussi avec la fin de la session (`Ended.error`) : gardé pour que l'écran de fin le montre tel quel.
        shareEndText = text
        android.util.Log.i("KyberNow", "partage : fin ${listOf("arrêté", "retiré", "format illisible").getOrElse(end) { end.toString() }}")
    }

    // MARK: - Prêt de l'ordinateur

    override fun onLendNotice(json: String, text: String) {
        LendNotice.parse(json)?.let { lendNotice.value = it }
        // Le préavis reste un moment à l'écran ; la barre dit ensuite le temps qui reste.
        if (text.isNotBlank()) show(Capsule.LendNotice(text), 12_000)
    }

    override fun onLendEnd(end: Int, text: String) {
        lendEnd = LendEnd.of(end)
        lendEndText = text
        android.util.Log.i("KyberNow", "prêt : fin ${lendEnd}")
    }

    override fun onUpscaleCut(text: String) {
        upscale.value = readUpscale?.invoke()
        show(Capsule.UpscaleCut(text), 6000)
    }

    override fun onPyroWaveFallback(format: String, text: String) {
        android.util.Log.w("KyberNow", "PyroWave : n'a pas pu démarrer, image en $format pour la session")
        // Retenu jusqu'au prochain lancement : ni Auto ni « Format vidéo » ne le reprennent (la sonde le redira).
        fr.leslignesclaires.kybernow.model.PyroWave.failed()
        if (text.isNotBlank()) show(Capsule.PyroWaveFallback(text), 6000)
    }

    override fun onMicrophone(json: String, notice: String?) {
        mic.value = Mic.parse(json)
        if (!notice.isNullOrBlank()) show(Capsule.MicNotice(notice))
    }

    /** La vue du prêt a déjà été lue dans cette session : ce qui s'y ajoute vient d'arriver. */
    private var lendRead = false

    /** Jusqu'à quand une demande ou un créneau tient (horloge de l'appareil, [clockMs]) : deux minutes depuis son arrivée ici. */
    private val lendEnds = java.util.concurrent.ConcurrentHashMap<String, Long>()

    /** Ce qu'il reste à une demande, en millisecondes : l'heure de l'ordinateur, qui peut avancer ou retarder, n'y entre pas. */
    fun lendLeft(id: String) = ((lendEnds[id] ?: 0) - clockMs()).coerceAtLeast(0)

    /** La vue du prêt, d'où qu'elle vienne. La demande à l'écran a sa réponse, ou a été retirée : l'avis s'en va. */
    fun lendSeen(now: LendView?) {
        // Déjà là quand la session s'ouvre : sa date d'arrivée chez l'ordinateur sert de repère, si elle est plausible.
        val age = { r: fr.leslignesclaires.kybernow.core.LendRequest -> if (lendRead || r.since == null) 0 else (System.currentTimeMillis() - r.since * 1000).takeIf { it in 0 until LEND_ASK_MS } ?: 0 }
        now?.requests.orEmpty().let { all -> lendEnds.keys.retainAll(all.map { it.id }.toSet()); all.forEach { r -> lendEnds.putIfAbsent(r.id, clockMs() + LEND_ASK_MS - age(r)) } }
        if (now != null) lendRead = true
        lend.value = now
        main.post { (capsule.value as? Capsule.LendRequest)?.let { c -> if (c.id.isNotEmpty() && lend.value?.requests.orEmpty().none { it.id == c.id }) dismiss() } }
    }

    override fun onLend(json: String?) {
        val now = LendView.parse(json, codeFormat)
        val before = lend.value
        lendSeen(now)
        // Une nouvelle demande : son prénom dans une capsule (« Léa veut emprunter l'ordinateur. ») ; la choisir ouvre le panneau.
        val known = before?.requests.orEmpty().map { it.id }
        now?.requests?.filter { it.id !in known && !it.slot }?.forEach { onRequest?.invoke(it.id) }
        now?.requests?.firstOrNull { it.id !in known }?.let { r -> lendLeft(r.id).takeIf { it > 0 }?.let { show(Capsule.LendRequest(r.name, r.slot, r.id), it) }; return }
        // Le créneau d'un ami commence : l'avis du cœur, une fois.
        val notice = now?.notice
        if (notice != null && notice.reason == LendNoticeReason.SLOT_START && notice != before?.notice) {
            lendNoticeText(notice, now.borrower?.name ?: "")?.takeIf { it.isNotBlank() }?.let { show(Capsule.LendHostNotice(it), 8000) }
        }
    }

    // MARK: - Enregistrement de la session

    /** Un avis de cinq secondes par étape, jamais gardé sur l'image ; ouvert, le titre se voit : rien à dire. */
    override fun onTitle(json: String) {
        val p = Titles.progress(json, titleName ?: return, computerName)
        main.post {
            if (p.text == titleSaid) return@post
            titleSaid = p.text
            if (p.text.isNotEmpty()) show(Capsule.TitleNotice(p.text, p.problem), 5000) else if (capsule.value is Capsule.TitleNotice) dismiss()
        }
    }

    override fun onRecording(json: String, notice: String?) {
        RecordingState.parse(json, clockMs())?.let { recording.value = it }
        if (!notice.isNullOrBlank()) show(Capsule.RecordingNotice(notice), 6000)
    }

    /** Les formes du pointeur déjà vues (flèche, main, texte…) : une image par forme, pas par changement (AND-26). */
    private val pointerShapes = ShapeCache<Bitmap>(16)

    override fun onPointer(hasPosition: Boolean, x: Double, y: Double, remoteHidden: Boolean, width: Int, height: Int, hotX: Int, hotY: Int, pixels: IntArray?) {
        if (pixels != null && width > 0 && height > 0) {
            val bmp = pointerShapes.get(width, height, hotX, hotY, pixels) {
                Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888).apply { isPremultiplied = true }
            }
            pointerShape.value = bmp to (hotX to hotY)
        }
        val prev = pointer.value
        val shownAt = if (!remoteHidden && prev.remoteHidden) System.currentTimeMillis() else if (remoteHidden) 0 else prev.shownAt.takeIf { it > 0 } ?: System.currentTimeMillis()
        pointer.value = PointerState(hasPosition, x, y, remoteHidden, shownAt)
    }

    // MARK: - Presse-papiers (lu seulement quand l'ordinateur le demande)

    private val clipboard = context.getSystemService(ClipboardManager::class.java)
    private val clipChanges = AtomicLong(0)
    /** Notre propre écriture : son avis de changement (qui arrive après) ne compte pas. */
    private val ownWrite = java.util.concurrent.atomic.AtomicBoolean(false)
    private val clipListener = ClipboardManager.OnPrimaryClipChangedListener {
        if (!ownWrite.getAndSet(false)) clipChanges.incrementAndGet()
    }

    init {
        main.post { clipboard?.addPrimaryClipChangedListener(clipListener) }
    }

    fun close() {
        main.post { clipboard?.removePrimaryClipChangedListener(clipListener) }
    }

    override fun clipChangeCount(): Long = clipChanges.get()

    override fun clipHasText(): Boolean = clipboard?.primaryClipDescription?.hasMimeType("text/*") == true

    override fun clipText(): String? = runCatching { clipboard?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString() }.getOrNull()

    override fun clipSetText(text: String) {
        copyText(text)
    }

    /**
     * Écrit [text] dans le presse-papiers de l'appareil sans que l'ordinateur le prenne pour une copie
     * de l'utilisateur (« Copier le lien » : le lien du partage ne va pas coller sur l'ordinateur) ;
     * `false` si Android refuse.
     */
    fun copyText(text: String): Boolean {
        val manager = clipboard ?: return false
        ownWrite.set(true)
        val ok = runCatching { manager.setPrimaryClip(ClipData.newPlainText("KyberNow", text)) }.isSuccess
        if (!ok) ownWrite.set(false)
        return ok
    }
}

/** Une demande d'emprunt attend deux minutes, comme chez l'ami ; un invité, lui, entre aussi par le panneau. */
private const val LEND_ASK_MS = 120_000L
private const val SHARE_ASK_MS = 6_000L
