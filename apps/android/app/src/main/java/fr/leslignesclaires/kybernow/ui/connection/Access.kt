package fr.leslignesclaires.kybernow.ui.connection

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.Journey
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Unfold
import fr.leslignesclaires.kybernow.ui.cristal.Who
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.sideFor
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** « Le mot de passe a changé » : le nouveau, ou un code. [refused] : il a été refusé. */
@Composable
fun PasswordPage(name: String, form: Form, enter: (String) -> Unit, askCode: () -> Unit, back: () -> Unit, modifier: Modifier = Modifier, refused: Boolean = false, busy: Boolean = false, top: Dp = 0.dp, bottom: Dp = 0.dp, start: Dp = 0.dp, width: Dp = 0.dp) {
    val t = texts()
    var value by remember { mutableStateOf("") }
    Journey(
        form, t.link("start.passwordChanged.thePasswordHasChanged"), modifier, Who(name), t.link("start.passwordChanged.noLongerAcceptsTheOne", "n" to name), back = back, top = top, bottom = bottom, start = start, width = width, focusFirst = false,
        acts = listOf(JourneyAct(t.link("start.common.connect"), Kind.Primary, enabled = value.isNotEmpty() && !busy) { enter(value) }, JourneyAct(t.link("start.passwordChanged.askForAccessWithA"), go = askCode)),
    ) {
        JourneyField(
            t.link("start.passwordChanged.newPassword"), value, { value = it }, Modifier.widthIn(max = if (form == Form.Tv) 720.dp else if (form == Form.Phone) 700.dp else 420.dp), secret = true,
            note = if (refused) t.link("start.credentials.passwordRefusedCheckTheCapital") else t.link("start.credentials.thisDeviceKeepsItIn"), error = refused,
            keyboard = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go), actions = KeyboardActions(onGo = { if (value.isNotEmpty()) enter(value) }), focusFirst = form == Form.Tv,
        )
    }
}

/**
 * « Cet appareil ne reconnaît plus {nom} » : son certificat a changé. [before], [now] : les deux empreintes, par groupes de
 * quatre. Rien n'est accepté d'office : la personne dit qu'elle a réinstallé la Station, puis compare avec Admin.
 */
@Composable
fun ReinstalledPage(name: String, before: String, now: String, form: Form, accept: () -> Unit, refuse: () -> Unit, back: () -> Unit, modifier: Modifier = Modifier, top: Dp = 0.dp, bottom: Dp = 0.dp, start: Dp = 0.dp, width: Dp = 0.dp, open: Boolean = false, ready: Boolean = true) {
    val t = texts()
    val p = LocalCristal.current
    val tv = form == Form.Tv
    var shown by remember { mutableStateOf(open) }
    Journey(
        form, t.link("start.reinstalled.thisDeviceNoLongerRecognises", "n" to name), modifier, Who(name), t.link("start.reinstalled.thatsNormalIfYouReinstalled"), back = back, top = top, bottom = bottom, start = start, width = width,
        acts = listOf(JourneyAct(t.link("start.reinstalled.iReinstalledIt"), Kind.Primary, enabled = ready, go = accept), JourneyAct(t.link("start.reinstalled.dontConnect"), go = refuse)),
    ) {
        val compare = t.link("start.reinstalled.compareBeforeAndNow")
        val row = @Composable { ink: Color ->
            Row(Modifier.heightIn(min = if (tv) 72.dp else 44.dp), Arrangement.spacedBy(if (tv) 18.dp else 10.dp), Alignment.CenterVertically) {
                KText(compare, KnStyle.body(if (tv) 28f else 16f, 600), color = ink)
                Picto(Icons.bas, sideFor(if (tv) 22f else 13f), Modifier.rotate(if (shown) 180f else 0f), ink)
            }
        }
        if (tv) TvPressable({ shown = !shown }, Modifier.offset(x = (-22).dp)) { f -> Box(Modifier.ground(if (f) p.text else Color.Transparent, CutShape(12.dp)).padding(horizontal = 22.dp)) { row(if (f) Color(0xFF05070A) else p.text) } }
        else Pressable({ shown = !shown }) { row(p.text) }
        Unfold(shown) {
            Column(Modifier.padding(top = 8.dp, bottom = 2.dp), Arrangement.spacedBy(10.dp)) {
                for ((k, v) in listOf("before" to before, "now" to now)) Row(verticalAlignment = Alignment.CenterVertically) {
                    KText(t.link("start.reinstalled.$k"), KnStyle.body(if (tv) 28f else 16f), Modifier.width(if (tv) 200.dp else if (form == Form.Phone) 84.dp else 110.dp), p.muted)
                    Fingerprint(v, if (tv) 30f else 17f)
                }
            }
        }
    }
}

/** Une empreinte courte, en groupes, en chasse fixe. */
@Composable
fun Fingerprint(groups: String, text: Float, modifier: Modifier = Modifier) {
    Row(modifier.semantics(mergeDescendants = true) { contentDescription = groups.toList().joinToString(" ") }, Arrangement.spacedBy((text * 0.7f).dp)) {
        for (g in groups.split(' ')) KText(g, KnStyle.mono(text, 500, tracking = 0f), spoken = "")
    }
}
