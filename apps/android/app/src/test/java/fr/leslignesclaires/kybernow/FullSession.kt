package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.model.HostSettings
import android.content.Context
import fr.leslignesclaires.kybernow.core.LendCodeView
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendHostState
import fr.leslignesclaires.kybernow.core.LendKind
import fr.leslignesclaires.kybernow.core.LendRequest
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.RecordingState
import fr.leslignesclaires.kybernow.core.RecordingTexts
import fr.leslignesclaires.kybernow.core.RouteInfo
import fr.leslignesclaires.kybernow.core.RouteTransport
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareImage
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareRelay
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.core.ShareState
import fr.leslignesclaires.kybernow.core.ShareVia
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.Mic
import fr.leslignesclaires.kybernow.model.PenChoice
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.session.BitratePoint
import fr.leslignesclaires.kybernow.session.ConsoleUi
import fr.leslignesclaires.kybernow.session.DisplayInfo
import fr.leslignesclaires.kybernow.session.Phase
import fr.leslignesclaires.kybernow.session.Second
import fr.leslignesclaires.kybernow.session.SessionActions
import fr.leslignesclaires.kybernow.session.SessionState
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.Shortcut
import fr.leslignesclaires.kybernow.session.TargetBitrate
import fr.leslignesclaires.kybernow.session.WatchUi

/** Les textes du cœur, dans les deux langues : le faux cœur des essais de mise en page. */
internal class BilingualCore(private val fr: Boolean) : FakeCore() {
    override fun relayPathLabel(transport: Int) =
        (if (fr) listOf("Direct", "Par le relais", "Par le relais (TCP)") else listOf("Direct", "Through the relay", "Through the relay (TCP)")).getOrNull(transport)
    override fun lendWarning(os: String) = if (fr) super.lendWarning(os)
    else "Your friend plays in your Windows session. They see neither your desktop nor your windows, but a game can read your files: lend to friends you trust."
    override fun pyrowaveLoweredText(width: Int, height: Int, refresh: Int, mbps: Int) =
        if (fr) super.pyrowaveLoweredText(width, height, refresh, mbps) else "Resolution lowered to $width × $height to fit in $mbps Mbit/s."
}

/** Des actions qui se notent. */
internal class SeenActions : SessionActions {
    val calls = mutableListOf<String>()
    override fun resume() { calls += "reprendre" }
    override fun quit() { calls += "quitter" }
    override fun setProfile(p: Profile) { calls += "profil" }
    override fun setMouseMode(m: Int) { calls += "souris" }
    override fun setDirectTouch(on: Boolean) { calls += "toucher" }
    override fun setRemoteMouse(on: Boolean) { calls += "télécommande" }
    override fun setPadMouse(on: Boolean) { calls += "manette" }
    override fun shortcut(s: Shortcut) { calls += "touche" }
    override fun key(scancode: Int) {}
    override fun text(s: String) {}
    override fun restoreMode() { calls += "remettre" }
    override fun pickDisplay(id: Int) { calls += "écran" }
    override fun openKeyboard(open: Boolean) { calls += "clavier" }
    override fun setOnScreenPad(on: Boolean) { calls += "manette à l'écran" }
    override fun setPadLayout(simple: Boolean) {}
    override fun share() { calls += "partager" }
    override fun shareNewCode() {}
    override fun shareSetPads(guest: ShareGuest, on: Boolean) {}
    override fun shareSetKeyboardMouse(guest: ShareGuest, on: Boolean) {}
    override fun shareAccept(guest: ShareGuest) {}
    override fun shareRefuse(guest: ShareGuest) {}
    override fun shareRemove(guest: ShareGuest) {}
    override fun shareStop() {}
    override fun shareCopyLink() {}
    override fun setShareQuality(quality: ShareQuality) {}
    override fun lend() { calls += "prêter" }
    override fun record() { calls += "enregistrer" }
    override fun switchToHevc() { calls += "hevc" }
    override fun retestAuto() { calls += "test" }
    override fun cameraStatsLine() = "1280 × 720 · 30"
}

/**
 * La session la plus chargée de chaque rôle (docs/link-ui.md, « Barre de session ») : par le relais, PyroWave hors câble,
 * HDR, micro, caméra, stylet, deux écrans, un partage à quatre invités et deux demandes, un prêt demandé, un
 * enregistrement en cours, « Remettre 2560 × 1440 ».
 */
internal class FullSession(private val context: Context, private val fr: Boolean, private val tv: Boolean) {
    val actions = SeenActions()
    private val now = System.currentTimeMillis() / 1000
    private fun t(french: String, english: String) = if (fr) french else english

    private fun base(): SessionState = SessionState(context, Gamepads(context)).apply {
        phase.value = Phase.STREAMING
        firstImageAt.set(1)
        second.value = Second(8.1, 3.4, 120, 0, 0, 0, 246.0, doubleArrayOf(1.2, 2.1, 0.4, 1.6, 1.9, 0.9), target = TargetBitrate(246_000_000, 300_000_000, 1))
        history.value = List(30) { second.value!! }
        bitrateHistory.value = List(30) { BitratePoint(246.0, 300.0) }
        mode.value = Triple(3840, 2160, 120)
        videoSize.value = 3840 to 2160
        audioOutput.value = 8 to 10.7
        decoder.value = "PyroWave (Vulkan)"
        route.value = RouteInfo(RouteTransport.RELAY, "share.kybernow.app", 14.0, 3.5)
        recording.value = RecordingState(
            available = true, allowed = true, active = true, elapsed = 134, receivedAt = clockMs(),
            texts = RecordingTexts(
                t("Enregistrer", "Record"), t("Enregistrement · {time}", "Recording · {time}"), "", "", t("Arrêter l'enregistrement", "Stop recording"),
                t("Sur l'ordinateur", "On the computer"), "", "", t("Enregistrement", "Recording"), "", "",
            ),
        )
    }

    /** « Raccourcis » dans la barre ou le menu : un clavier et une manette branchés, les textes du cœur. */
    private fun SessionUi.withShortcuts() = apply {
        keyboardPlugged = true
        padPlugged = true
        shortcutTexts = ShortcutsFixtures.texts(if (tv) "session_androidtv_manette" else "session_android_clavier_manette", if (fr) "fr" else "en")
    }

    /** La liste des raccourcis d'une session (ou d'une partie), telle que le cœur la donne. */
    fun shortcuts(console: Boolean = false) =
        ShortcutsFixtures.sheet(if (console) "partie_android" else if (tv) "session_androidtv_manette" else "session_android_clavier_manette", if (fr) "fr" else "en")

    /** L'avis du début de session. */
    fun reminder() = ShortcutsFixtures.reminder(if (tv) "session_androidtv_manette" else "session_android_clavier_manette", if (fr) "fr" else "en")

    private fun SessionUi.common() = withShortcuts().apply {
        passageDone = true
        hdrState = HdrState(true, true)
        micShown = !tv
        mic = Mic(on = true, state = Mic.ON, lit = true, sent = true, label = t("Micro", "Microphone"), tile = t("Envoyé", "Sent"))
        pen = PenChoice(true, "pressure", t("Stylet", "Pen"), t("Pression", "Pressure"))
        pyroLink = PyroWaveLink.WIFI
        if (tv) menuOpen = true else barOpen = true
    }

    fun guests() = listOf(
        ShareGuest("g1", "Léa", "ios", ShareRole.SPECTATOR, since = now - 42, via = ShareVia.RELAY),
        ShareGuest("g2", "Jean-Christophe", "android", ShareRole.PLAYER_KBM, since = now - 3700),
        ShareGuest("g3", "Zoé", "webos", ShareRole.KBM, since = now - 300, via = ShareVia.RELAY),
        ShareGuest("g4", "Max", "web", ShareRole.PLAYER, since = now - 720, image = ShareImage(ShareQuality.P720_30, followsHost = false, reason = "asked", label = "720p · 30 Hz")),
    )

    fun shared() = ShareState(
        "428913", "428 913", "kybernow://join?host=192.168.1.20&port=41234&fp=sha256:ab&code=428913", "https://share.kybernow.app/j/428913",
        guests(), ShareRelay.JOINED,
        listOf("Hugo", "Marie-Antoinette").mapIndexed { i, n -> ShareGuest("p$i", n, "ios", ShareRole.SPECTATOR, since = now - 20, pending = true, via = ShareVia.RELAY) },
    )

    fun lent(code: Boolean = false) = LendView(
        true, LendHostState.FREE, requests = listOf(LendRequest("l1", "Léa", LendKind.FRIEND, "ios", ShareVia.RELAY, 100, LendSteam.FRIEND, false)),
        code = if (!code) null else LendCodeView("123456", "123 456", "kybernow://join?code=123456", "https://share.kybernow.app/j/123456", LendDuration.TWO_HOURS, LendSteam.FRIEND, null, ShareRelay.JOINED),
    )

    /** L'hôte, tout à la fois. */
    fun host(setup: SessionUi.() -> Unit = {}) = SessionUi("PC-DE-MATTHIEU", tv, base(), actions, computerName = "PC-DE-MATTHIEU", lendWarningText = BilingualCore(fr).lendWarning("Windows")).common().apply {
        settings = HostSettings(codec = "pyrowave")
        pyroOffered = true
        state.cameraOffered.value = true
        state.cameraState.value = 2
        state.virtualDisplay.value = false
        state.displays.value = listOf(DisplayInfo(1, 3840, 2160), DisplayInfo(2, 2560, 1440))
        state.display.value = DisplayInfo(1, 3840, 2160)
        state.restoreOffer.value = 2560 to 1440
        state.share.value = shared()
        state.lend.value = lent()
        setup()
    }

    /** L'hôte, une session toute simple. */
    fun plainHost(setup: SessionUi.() -> Unit = {}) = SessionUi("Atelier", tv, base(), actions, computerName = "Atelier").apply {
        passageDone = true
        settings = HostSettings()
        state.decoder.value = "c2.qti.hevc.decoder"
        state.route.value = null
        state.recording.value = state.recording.value?.copy(active = false)
        if (tv) menuOpen = true else barOpen = true
        setup()
    }

    /** Un invité qui a tous les droits, ou un spectateur ; l'hôte enregistre. */
    fun guest(role: ShareRole, setup: SessionUi.() -> Unit = {}) =
        SessionUi(t("Invité sur PC-DE-MATTHIEU", "Guest on PC-DE-MATTHIEU"), tv, base(), actions, guest = true, computerName = "PC-DE-MATTHIEU").common().apply {
            state.shareRole.value = role
            state.shareImage.value = ShareImage(ShareQuality.AUTO, followsHost = false, reason = "asked", label = "1080p · 60 Hz")
            setup()
        }

    /** Qui regarde avec son compte, un ordinateur à plusieurs écrans. */
    fun watcher(setup: SessionUi.() -> Unit = {}) = SessionUi(
        t("Regarder PC-DE-MATTHIEU", "Watch PC-DE-MATTHIEU"), tv, base(), actions, guest = true, computerName = "PC-DE-MATTHIEU",
        watch = WatchUi(t("Arrêter de regarder", "Stop watching"), t("Écran", "Screen"), listOf(1 to t("Écran 1 — 3840 × 2160", "Screen 1 — 3840 × 2160"), 2 to t("Écran 2 — 2560 × 1440", "Screen 2 — 2560 × 1440"))),
    ).common().apply {
        state.shareRole.value = ShareRole.SPECTATOR
        state.shareImage.value = ShareImage(ShareQuality.AUTO, followsHost = false, reason = "asked", label = "1080p · 60 Hz")
        state.watchDisplay.value = 1
        setup()
    }

    /** L'ami à qui l'ordinateur est prêté. */
    fun borrower(setup: SessionUi.() -> Unit = {}) = SessionUi(
        t("Ordinateur de Jean-Christophe", "Jean-Christophe's computer"), tv, base(), actions, computerName = "PC-SALON", borrower = true, lender = "Jean-Christophe", lendUntil = now + 4800,
    ).common().apply {
        state.cameraOffered.value = true
        state.cameraState.value = 2
        setup()
    }

    /** Une partie sur une console, par le relais. */
    fun console(setup: SessionUi.() -> Unit = {}) =
        SessionUi("PS5-Salon", tv, base(), actions, console = ConsoleUi({}, {}, {}, {})).withShortcuts().apply {
            passageDone = true
            state.decoder.value = "c2.qti.hevc.decoder"
            if (tv) menuOpen = true else barOpen = true
            setup()
        }
}
