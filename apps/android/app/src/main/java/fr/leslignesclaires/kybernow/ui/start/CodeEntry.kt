package fr.leslignesclaires.kybernow.ui.start

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** Les chiffres d'un texte, [slots] au plus. */
private fun digits(text: String, slots: Int) = text.filter { it in '0'..'9' }.take(slots)

/**
 * Un code à recopier : [slots] chiffres, en deux groupes. Au doigt, le clavier numérique d'Android ; à la télé, les cases, et
 * le pavé dessous si [pad]. [bad] : refusé, et pourquoi (dit au lecteur d'écran).
 */
@Composable
fun CodeEntry(code: String, onCode: (String) -> Unit, label: String, slots: Int, bad: String?, go: () -> Unit, pad: Boolean = true) {
    if (!LocalTv.current) return Typed(code, onCode, label, slots, bad, go)
    Digits(code, slots / 2, if (slots > 6) 46f else 62f, slots = slots, at = if (code.length < slots) code.length else -1, bad = bad != null, typed = true)
    if (pad) Pad(code, slots, Modifier.padding(top = 24.dp), onCode)
}

/** Les cases, et le clavier numérique d'Android dessous : une seule zone de texte, collable. */
@Composable
private fun Typed(code: String, onCode: (String) -> Unit, label: String, slots: Int, bad: String?, go: () -> Unit) {
    BasicTextField(
        code, { onCode(digits(it, slots)) }, Modifier.semantics { contentDescription = label; if (bad != null) error(bad) }, singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Go), keyboardActions = KeyboardActions(onGo = { go() }), cursorBrush = SolidColor(Color.Transparent), textStyle = TextStyle(color = Color.Transparent),
        decorationBox = { inner -> Box { Box(Modifier.size(1.dp)) { inner() }; Digits(code, slots / 2, if (LocalWide.current) 32f else if (slots > 6) 25f else 29f, slots = slots, at = if (code.length < slots) code.length else -1, bad = bad != null, typed = true) } },
    )
}

/** Le pavé de la télécommande : la croix déplace, OK tape. */
@Composable
fun Pad(code: String, slots: Int, modifier: Modifier = Modifier, onCode: (String) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val key = @Composable { label: String, m: Modifier, go: () -> Unit ->
        TvPressable(go, m, label = label.ifEmpty { t.link("start.common.delete") }) { f ->
            Box(Modifier.size(165.3.dp, 82.dp).ground(if (f) p.text else Color.Transparent, CutShape(12.dp), if (f) Color.Transparent else p.lineStrong, 2.dp), Alignment.Center) {
                val ink = if (f) Color(0xFF05070A) else p.text
                if (label.isEmpty()) Picto(Icons.retour, 34.dp, color = ink) else KText(label, KnStyle.body(34f, 600), color = ink, spoken = "")
            }
        }
    }
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        for (r in 0..2) Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { for (c in 1..3) { val n = "${r * 3 + c}"; key(n, if (n == "1") Modifier.focusRequester(first) else Modifier) { onCode(digits(code + n, slots)) } } }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { Spacer(Modifier.width(165.3.dp)); key("0", Modifier) { onCode(digits(code + "0", slots)) }; key("", Modifier) { onCode(code.dropLast(1)) } }
    }
}
