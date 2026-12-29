package fr.leslignesclaires.kybernow.vitrine

import android.content.Context
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.core.LendCodeView
import fr.leslignesclaires.kybernow.core.LendDuration
import fr.leslignesclaires.kybernow.core.LendHostState
import fr.leslignesclaires.kybernow.core.LendSteam
import fr.leslignesclaires.kybernow.core.LendView
import fr.leslignesclaires.kybernow.core.ShareRelay
import fr.leslignesclaires.kybernow.core.ShareState
import fr.leslignesclaires.kybernow.core.RecordingState
import fr.leslignesclaires.kybernow.core.RecordingTexts
import fr.leslignesclaires.kybernow.core.RouteInfo
import fr.leslignesclaires.kybernow.core.RouteTransport
import fr.leslignesclaires.kybernow.core.ShareGuest
import fr.leslignesclaires.kybernow.core.ShareQuality
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.HdrState
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.model.Mic
import fr.leslignesclaires.kybernow.model.PenChoice
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.session.BitratePoint
import fr.leslignesclaires.kybernow.session.Capsule
import fr.leslignesclaires.kybernow.session.DisplayInfo
import fr.leslignesclaires.kybernow.session.Phase
import fr.leslignesclaires.kybernow.session.Second
import fr.leslignesclaires.kybernow.session.SessionActions
import fr.leslignesclaires.kybernow.session.SessionOverlay
import fr.leslignesclaires.kybernow.session.SessionState
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.Shortcut
import fr.leslignesclaires.kybernow.session.TargetBitrate
import fr.leslignesclaires.kybernow.session.bar.HandleView
import fr.leslignesclaires.kybernow.session.bar.Panel
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import kotlinx.coroutines.flow.MutableStateFlow
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Une session inventée, avec les valeurs des maquettes. */
private object Nothing : SessionActions {
    override fun resume() {}
    override fun quit() {}
    override fun setProfile(p: Profile) {}
    override fun setMouseMode(m: Int) {}
    override fun setDirectTouch(on: Boolean) {}
    override fun setRemoteMouse(on: Boolean) {}
    override fun setPadMouse(on: Boolean) {}
    override fun shortcut(s: Shortcut) {}
    override fun key(scancode: Int) {}
    override fun text(s: String) {}
    override fun restoreMode() {}
    override fun pickDisplay(id: Int) {}
    override fun openKeyboard(open: Boolean) {}
    override fun setOnScreenPad(on: Boolean) {}
    override fun setPadLayout(simple: Boolean) {}
    override fun share() {}
    override fun shareNewCode() {}
    override fun shareSetPads(guest: ShareGuest, on: Boolean) {}
    override fun shareSetKeyboardMouse(guest: ShareGuest, on: Boolean) {}
    override fun shareAccept(guest: ShareGuest) {}
    override fun shareRefuse(guest: ShareGuest) {}
    override fun shareRemove(guest: ShareGuest) {}
    override fun shareStop() {}
    override fun shareCopyLink() {}
    override fun setShareQuality(quality: ShareQuality) {}
}

private enum class Who { HOST, GUEST, FRIEND }

private fun fake(context: Context, d: VitrineData.Lang, t: Texts, tv: Boolean, who: Who, of: String): SessionUi {
    val st = SessionState(context, KyberNowApp.instance.gamepads).apply {
        phase.value = Phase.STREAMING
        firstImageAt.set(1)
        val chain = if (tv) doubleArrayOf(0.9, 2.6, 0.5, 1.2, 1.6, 4.0) else doubleArrayOf(0.9, 2.6, 0.5, 2.7, 1.6, 2.2)
        val mbps = if (tv) 51.0 else 49.0
        second.value = Second(chain.sum(), if (tv) 2.1 else 4.2, if (tv) 60 else 120, 0, 0, 0, mbps, chain, target = TargetBitrate(if (tv) 60_000_000 else 49_000_000, if (tv) 60_000_000 else 49_000_000, 0))
        history.value = List(30) { second.value!! }
        bitrateHistory.value = List(30) { BitratePoint(mbps, if (tv) 60.0 else 49.0) }
        mode.value = if (tv) Triple(3840, 2160, 60) else Triple(2622, 1206, 120)
        videoSize.value = if (tv) 3840 to 2160 else 2622 to 1206
        decoder.value = "HEVC"
        hdr.value = true
        audioOutput.value = (if (tv) 6 else 2) to 20.0
        route.value = RouteInfo(RouteTransport.DIRECT, null, null, null)
        displays.value = listOf(DisplayInfo(1, if (tv) 3840 else 2560, if (tv) 2160 else 1440), DisplayInfo(2, 1920, 1080))
        display.value = displays.value[0]
        cameraOffered.value = true
        recording.value = RecordingState(available = true, allowed = true, active = false, elapsed = 0, receivedAt = 0, texts = RecordingTexts("", "", "", "", "", "", "", "", "", "", ""))
    }
    val name = d.name(of)
    val ui = SessionUi(if (who == Who.GUEST) t.session("guest.guestOn", "n" to name) else name, tv, st, Nothing, guest = who == Who.GUEST, computerName = name, tint = d.tint(of), lendWarningText = fr.leslignesclaires.kybernow.core.Core.lendWarning("windows"), borrower = who == Who.FRIEND, lender = "Sam", lendUntil = System.currentTimeMillis() / 1000 + 4790)
    return ui.apply {
        passageDone = true
        if (who == Who.HOST) settings = HostSettings(padView = "auto")
        others = listOf("studio", "montage", "attic").map { fr.leslignesclaires.kybernow.session.Other(d.name(it), it != "attic", d.tint(it)) }
        av1 = true
        t.session("common.shortcuts").let { w -> shortcutTexts = fr.leslignesclaires.kybernow.core.ShortcutTexts(w, w, w, w, w, w, w, w) }
        st.shownPads = MutableStateFlow(listOfNotNull(pad(0, if (t.french) "DualSense de Camille" else "Camille’s DualSense", 0x054C), if (tv) pad(1, if (t.french) "Manette Xbox" else "Xbox controller", 0x045E) else null))
        hdrState = if (who == Who.GUEST) HdrState.HIDDEN else HdrState(true, true)
        pyroOffered = true
        micShown = !tv
        mic = Mic()
        if (!tv) pen = PenChoice(true, title = t.session("common.pen"))
    }
}

private fun pad(slot: Int, name: String, vendor: Int) = Gamepad(slot, "", name, vendor, 0, 2, null, slot, false)

private fun SessionState.record() { recording.value = recording.value?.copy(active = true, elapsed = 134, receivedAt = clockMs()) }

internal fun sessionScreens() = with(VitrineScreens) {
    for ((key, tv) in listOf("telephone" to false, "tablette" to false, "tele" to true)) {
        fun screen(id: String, who: Who = Who.HOST, of: String = "main", open: Boolean = false, panel: Panel? = null, tab: Int = 0, change: SessionUi.(Texts) -> Unit = {}) = add("session.$key.$id") { s, d ->
            val t = texts()
            val context = LocalContext.current
            val ui = remember { fake(context, d, t, tv, who, of).apply { if (open || panel != null) { if (tv) menuOpen = true else barOpen = true }; this.shareTab = tab; this.panel = panel; inside = panel != null; change(t) } }
            SessionFrame(s, d, tv, ui, of)
        }
        screen("image")
        screen("ouvert", open = true)
        screen("pan.ordi", panel = Panel.COMPUTER)
        screen("pan.stats", panel = Panel.STATS)
        screen("pan.image", panel = Panel.PICTURE)
        screen("pan.son", panel = Panel.SOUND)
        screen("pan.commandes", panel = Panel.CONTROLS)
        screen("pan.partage", panel = Panel.SHARE)
        screen("pan.preter", panel = Panel.SHARE, tab = 1)
        screen("pan.enreg", panel = Panel.SHARE, tab = 2)
        screen("etat.invite", Who.GUEST) { state.record() }
        screen("etat.invite.ouvert", Who.GUEST, open = true) { state.record(); state.shareRole.value = ShareRole.SPECTATOR }
        screen("etat.ami.ouvert", Who.FRIEND, open = true)
        screen("etat.enregistrement") { state.record() }
        screen("etat.enregistrement.ouvert", open = true) { state.record() }
        screen("etat.reprise") { state.capsule.value = Capsule.Reconnecting(1, 5) }
        if (!tv) screen("micro", open = true) { t -> micChoice = true; mic = Mic(on = true, state = Mic.ON, lit = true, sent = true, label = t.session("common.microphone"), tile = t.session("micro.on")); state.capsule.value = Capsule.MicNotice(t.session("micro.microphoneSentTo", "n" to computerName)) }
        if (!tv) screen("manette") { padShown = true }
        if (!tv) screen("manette.complete") { padShown = true; pad.setLayout(true) }
        if (!tv) screen("clavier") { keyboardOpen = true }
        screen("ouvert.travail", of = "montage", open = true) { settings = HostSettings(profile = Profile.DESKTOP, padView = "auto"); profile = Profile.DESKTOP }
        screen("etat.relais") { relayed(); state.capsule.value = Capsule.ByRelay }
        screen("etat.relais.ouvert", open = true) { relayed() }
        screen("etat.directe.ouvert", open = true)
        screen("etat.faible") { slow(); state.capsule.value = Capsule.Weak(if (tv) 60 else 49, 24) }
        screen("etat.faible.ouvert", open = true) { slow() }
        screen("pan.partage.code", panel = Panel.SHARE) { state.share.value = shared("305718", "305 718") }
        screen("pan.preter.code", panel = Panel.SHARE, tab = 1) { t -> state.lend.value = LendView(true, LendHostState.FREE, code = LendCodeView("864207", "864 207", "kybernow://join?code=864207", "https://share.kybernow.app/j/864207", LendDuration.TWO_HOURS, LendSteam.FRIEND, null, ShareRelay.JOINED)) }
        for ((id, p) in listOf("ordi" to Panel.COMPUTER, "stats" to Panel.STATS, "image" to Panel.PICTURE, "son" to Panel.SOUND, "commandes" to Panel.CONTROLS)) screen("pan.$id.bas", panel = p) { bottom = true }
    }
}

private fun SessionUi.relayed() { state.route.value = RouteInfo(RouteTransport.RELAY, "share.kybernow.app", 12.0, 3.5) }
private fun SessionUi.slow() { state.second.value = state.second.value?.copy(latencyMs = 28.0, target = TargetBitrate(24_000_000, 49_000_000, 1)) }
private fun shared(code: String, text: String) = ShareState(code, text, "kybernow://join?host=pc.local&code=$code", "https://share.kybernow.app/j/$code", emptyList(), ShareRelay.JOINED)

@Composable
private fun SessionFrame(s: Shot, d: VitrineData.Lang, tv: Boolean, ui: SessionUi, of: String) = Box(Modifier.fillMaxSize().background(Color(0xFF05070A))) {
    d.picture(of)?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
    val t = texts()
    if (!tv && !ui.barOpen) AndroidView({ c -> HandleView(c, t.session("common.openTheSessionBar"), t.session("common.keyboard"), t.session("common.onScreenController")).apply { if (ui.padShown) { lower = HandleView.Lower.PAD; lit = true } } }, Modifier.align(if (ui.padShown) Alignment.TopEnd else Alignment.CenterEnd).padding(top = if (ui.padShown) 12.dp else 0.dp))
    SessionOverlay(ui)
}
