package fr.leslignesclaires.kybernow.ui.start

import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.runtime.remember
import androidx.compose.runtime.key
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.account.CodeStep
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.HomeBlock
import fr.leslignesclaires.kybernow.ui.settings.rememberQr
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeActions
import fr.leslignesclaires.kybernow.ui.welcome.WelcomeUi

/** La bienvenue, en trois pages : ce que fait l'app, le compte, le premier ordinateur. */
@Composable
fun WelcomePages(block: HomeBlock?, ui: WelcomeUi, a: WelcomeActions) {
    val t = texts()
    val mood = when (ui.page) { 0 -> Mood(1.0, 1.0, open = 0.105); 1 -> Mood(1.0, size = if (LocalConfiguration.current.let { it.screenWidthDp >= 600 && it.screenHeightDp >= 520 } && !LocalTv.current) JourneyBlock.Small else null); else -> Mood() }
    StartPage(block, mood) { x ->
        val tv = x.form == Form.Tv
        val phone = x.form == Form.Phone
        val wide = x.form == Form.Tablet || x.form == Form.TabletPortrait
        // La marque prend une ligne de plus en haut, l'avancement une de plus en bas.
        val top = if (phone) x.top + 14.dp else x.top
        val low = if (phone) maxOf(34.dp, x.bottom + 14.dp) else x.bottom
        when (ui.page) {
            0 -> Journey(
                x.form, t.link("start.welcomeScreen1.yourComputerOnAllYour"), lead = t.link("start.welcomeScreen1.playWorkAndGetBack"), big = true, top = x.top, bottom = low, start = x.start, end = x.end, width = x.width,
                acts = listOf(JourneyAct(t.link("start.common.continue"), Kind.Primary, go = a.next)),
            )
            1 -> {
                fun g(k: String) = t.link("start.welcomeScreen2.$k")
                Journey(
                    x.form, g("withAnAccountEverythingFollows"), lead = if (tv || phone) "" else g("yourComputersAreWaitingWherever"), alone = tv || phone || x.form == Form.PhoneLand, small = true, top = top, bottom = low, start = x.start, end = x.end, width = x.width, modifier = if (tv) Modifier.padding(end = 820.dp) else Modifier, titleSize = if (tv) 62f else null,
                    acts = listOfNotNull(
                        if (tv) null else if (ui.signingIn) JourneyAct(t.link("start.common.cancel"), go = a.cancelSignIn) else JourneyAct(signInLabel(), Kind.Primary, go = a.signIn), if (tv) null else JourneyAct(t.link("start.account.createAnAccount"), go = a.createAccount),
                        JourneyAct(t.link("start.account.continueWithoutAnAccount"), if (tv) Kind.Outline else Kind.Bare, go = a.next),
                    ),
                    footer = if (tv) null else ({ KText(if (ui.signingIn) t.link("start.account.signingIn") else g("youTypeYourPasswordOn").replace("{relais}", ui.relayLabel), KnStyle.body(if (phone) 14.5f else 15f), Modifier.padding(top = if (phone) 12.dp else 18.dp).align(if (phone) Alignment.CenterHorizontally else Alignment.Start), LocalCristal.current.textSecond, align = if (phone) 0 else -1) }),
                ) {
                    Gains(listOf(
                        Triple(Icons.route, g("awayFromHome"), g("reachYourComputerFromAnywhere")), Triple(Icons.devices, g("allYourDevices"), g("yourComputersShowUpOn")),
                        Triple(Icons.guests, g("shareAndLend"), g("inviteAFriendToPlay")), Triple(Icons.reglages, g("yourSettings"), g("profileFormatAndBitrateFollow")),
                    ))
                }
                if (tv) CodeCard(ui.code, ui.relayLabel, a.newCode, Modifier.offset(1210.dp, 201.6.dp))
            }
            else -> {
                fun g(k: String) = t.link("start.welcomeScreen3.$k")
                // Une fois, à l'ouverture : un ordinateur qui apparaît ensuite ne prend pas le focus, un OK lui enverrait le code.
                val first = remember { FocusRequester() }
                if (tv) ArrivalFocus(first)
                Steady(ui.announced.map { it.serviceName }) { Journey(x.form, g("addYourComputer"), lead = g("kybernowStationGoesOnThe"), alone = phone || x.form == Form.PhoneLand, top = top, bottom = low, start = x.start, end = x.end, width = x.width) {
                    if (ui.announced.isEmpty()) Waits(t.link("start.emptyHome.searchingThisNetwork"), Modifier.padding(bottom = if (tv) 14.dp else 8.dp))
                    else { Small(g("onThisNetwork")); Ways(Modifier.padding(bottom = if (tv) 14.dp else 8.dp)) { ui.announced.forEachIndexed { i, c -> key(c.serviceName) { Way(Icons.laptop, c.name, c.address, { a.addAnnounced(c) }, if (i == 0) Modifier.focusRequester(first) else Modifier, act = t.link("start.add.add")) } } } }
                    Ways {
                        Way(Icons.code, g("didAFriendGiveYou"), g("enterItToOpenTheir"), a.join, if (ui.announced.isEmpty()) Modifier.focusRequester(first) else Modifier)
                        Way(Icons.telecharger, g("stationNotInstalledYet"), ui.stationLabel, a.download, out = true)
                    }
                } }
            }
        }
        // Le logo en haut à gauche, « Passer » en haut à droite, l'avancement en bas : les mêmes d'une page à l'autre.
        val skip = t.link(if (ui.page == 2) "start.common.later" else "start.welcome.skip")
        val dark = LocalCristal.current.dark
        Box(Modifier.fillMaxSize()) {
            Image(painterResource(if (dark) R.drawable.kn_logo_link_spectre_dark else R.drawable.kn_logo_link_spectre_light), "KyberNow Link", if (tv) Modifier.offset(100.dp, 64.dp).width(326.9.dp) else if (wide) Modifier.padding(start = maxOf(40.dp, x.start + 16.dp), top = maxOf(36.dp, x.top + 12.dp)).width(185.8.dp) else Modifier.padding(start = maxOf(22.dp, x.start + 10.dp), top = maxOf(24.dp, x.top + 13.dp)).width(148.6.dp), contentScale = androidx.compose.ui.layout.ContentScale.FillWidth)
            if (tv) TvButton(skip, a.skip, Modifier.align(Alignment.TopEnd).padding(end = 86.dp, top = 46.dp), TvLook.Action)
            else KButton(skip, a.skip, Modifier.align(Alignment.TopEnd).padding(end = maxOf(if (wide) 28.dp else 8.dp, x.end), top = if (phone) maxOf(16.dp, x.top + 1.dp) else maxOf(24.dp, x.top)), Kind.Bare)
            Progress(ui.page, t.link("start.welcome.screenOf3", "n" to "${ui.page + 1}"), Modifier.align(Alignment.BottomCenter).padding(bottom = if (tv) 48.dp else if (phone || x.form == Form.PhoneLand) maxOf(24.dp, x.bottom + 2.dp) else maxOf(26.dp, x.bottom + 2.dp)), wide = wide)
        }
    }
}

/** À la télé : le QR code et le code, prêts dès la page du compte. */
@Composable
private fun CodeCard(step: CodeStep?, relay: String, again: () -> Unit, modifier: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    Column(modifier.size(560.dp, 676.8.dp).ground(p.band, CutShape(28.dp), p.line, 2.dp).padding(horizontal = 30.dp, vertical = 44.dp), Arrangement.spacedBy(26.dp), Alignment.CenterHorizontally) {
        KText(t.link("start.account.connectAnAccount"), KnStyle.body(32f, 620), align = 0)
        val code = (step as? CodeStep.Showing)?.code
        Box(Modifier.size(360.dp), Alignment.Center) {
            val qr = code?.let { rememberQr(it.urlComplete) }
            if (qr != null) Image(qr, t.link("start.tvAccount.qrCodeToSignIn"), Modifier.fillMaxSize(), filterQuality = androidx.compose.ui.graphics.FilterQuality.None)
            else when (step) {
                CodeStep.Denied -> TvButton(t.link("start.tvAccount.newCode"), again)
                is CodeStep.Failed -> KText(step.message, KnStyle.body(26f), color = p.warn, align = 0)
                else -> Waits(t.link("start.relay.checking"))
            }
        }
        if (code != null) {
            Digits(code.code.filter { it.isLetterOrDigit() }, 4, 38f)
            KText(code.urlLabel, KnStyle.body(26f), color = p.muted, align = 0)
        } else KText("$relay/tv", KnStyle.body(26f), color = p.muted, align = 0)
    }
}
