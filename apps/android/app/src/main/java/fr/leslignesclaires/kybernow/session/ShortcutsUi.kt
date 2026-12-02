package fr.leslignesclaires.kybernow.session

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.FormFactor
import fr.leslignesclaires.kybernow.core.ShortcutReminder
import fr.leslignesclaires.kybernow.core.ShortcutRow
import fr.leslignesclaires.kybernow.core.ShortcutSheet
import fr.leslignesclaires.kybernow.ui.Body
import fr.leslignesclaires.kybernow.ui.Eyebrow
import fr.leslignesclaires.kybernow.ui.Kn
import fr.leslignesclaires.kybernow.ui.KnIcon
import fr.leslignesclaires.kybernow.ui.KnIcons
import fr.leslignesclaires.kybernow.ui.LocalForm
import fr.leslignesclaires.kybernow.ui.LocalScale
import fr.leslignesclaires.kybernow.ui.Mono
import fr.leslignesclaires.kybernow.ui.neon
import fr.leslignesclaires.kybernow.ui.panel

/*
 * La liste des raccourcis et l'avis du début de session (docs/link-ui.md, « Raccourcis »), dessinés d'après le cœur
 * (`ShortcutSheet`, `ShortcutReminder`) : en session (par-dessus l'image, la barre ou le menu) et depuis les réglages.
 */

/**
 * Le panneau « Raccourcis », centré, sa croix « Fermer les raccourcis » ; un toucher à côté le ferme aussi (Échap, le
 * raccourci, B et Retour : l'activité). Il prend la hauteur de l'écran et défile : chaque ligne prend le focus (à la
 * télécommande, à la manette, aux flèches du clavier), la liste suit. Plein : il passe par-dessus la barre ou le menu.
 */
@Composable
internal fun ShortcutsSheet(sheet: ShortcutSheet, onClose: () -> Unit, modifier: Modifier = Modifier) {
    val s = LocalScale.current
    val first = remember { FocusRequester() }
    // Une image d'attente : la vue d'interface peut venir de passer de GONE à visible.
    LaunchedEffect(sheet) {
        withFrameNanos { }
        runCatching { first.requestFocus() }
    }
    Box(
        // Un toucher à côté ferme (sans prendre le focus : la télécommande reste dans le panneau).
        modifier.fillMaxSize().background(Kn.ink.copy(alpha = 0.55f))
            .pointerInput(onClose) { detectTapGestures { onClose() } }
            .testTag("raccourcis"),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier.navigationBarsPadding().padding(s.dp(if (s.tv) 28f else 14f)).widthIn(max = s.dp(720f))
                // Au téléviseur et au téléphone, toute la hauteur de l'écran ; à la tablette, celle de la liste, bornée par l'écran.
                .then(if (s.tv || LocalForm.current == FormFactor.PHONE) Modifier.fillMaxHeight() else Modifier)
                .opaquePanel()
                // Le panneau garde ses touchers : seul ce qui est à côté le ferme.
                .pointerInput(Unit) { detectTapGestures { } }
                // Le focus reste dans la liste : les flèches ne vont pas à la barre ou aux tuiles dessous.
                .focusProperties { onExit = { cancelFocusChange() } }
                .focusGroup()
                .verticalScroll(rememberScrollState()).padding(s.dp(22f)),
            verticalArrangement = Arrangement.spacedBy(s.dp(10f)),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Eyebrow(sheet.title, Modifier.weight(1f))
                BarIcon(KnIcons.close, sheet.close, onClose)
            }
            var index = 0
            sheet.sections.forEach { section ->
                Column(Modifier.padding(top = s.dp(8f)), verticalArrangement = Arrangement.spacedBy(s.dp(6f))) {
                    Body(section.title, size = 16f, weight = 600)
                    section.note?.let { Body(it, size = 13f, color = Kn.muted) }
                }
                section.rows.forEach { row ->
                    ShortcutLine(row, if (index++ == 0) Modifier.focusRequester(first) else Modifier)
                }
            }
        }
    }
}

/**
 * Une ligne : les touches à gauche dans une étiquette de touche, ce qu'elles font à droite, et en petit dessous quand
 * ça marche. À l'étroit (téléphone debout, textes agrandis), l'action passe sous les touches : rien n'est rogné.
 */
@Composable
private fun ShortcutLine(row: ShortcutRow, modifier: Modifier) {
    val s = LocalScale.current
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    val shape = RoundedCornerShape(12.dp)
    BoxWithConstraints(
        modifier.fillMaxWidth().neon(i, shape).focusable(interactionSource = i)
            .background(if (focused) Kn.frost.copy(alpha = 0.08f) else Kn.frost.copy(alpha = 0.03f), shape)
            .padding(horizontal = s.dp(12f), vertical = s.dp(10f)),
    ) {
        val keys = @Composable { m: Modifier ->
            Box(m.background(Kn.frost.copy(alpha = 0.08f), RoundedCornerShape(8.dp)).padding(horizontal = s.dp(10f), vertical = s.dp(6f))) {
                Mono(row.keys, size = 13f, color = Kn.frost, weight = 500)
            }
        }
        val action = @Composable { m: Modifier ->
            Column(m, verticalArrangement = Arrangement.spacedBy(s.dp(2f))) {
                Body(row.action, size = 15f)
                row.whenText?.let { Body(it, size = 12f, color = Kn.muted) }
            }
        }
        val width = maxWidth
        if (width >= s.dp(440f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.width(width * 0.42f)) { keys(Modifier) }
                Spacer(Modifier.width(s.dp(14f)))
                action(Modifier.weight(1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(s.dp(6f))) {
                keys(Modifier)
                action(Modifier)
            }
        }
    }
}

/**
 * L'avis du début de session, en bas de l'image : la capsule des avis brefs (icône, texte), qui ne prend ni le clavier
 * ni le focus.
 */
@Composable
internal fun ShortcutsReminderCapsule(reminder: ShortcutReminder, modifier: Modifier = Modifier) {
    val s = LocalScale.current
    val icon = when (reminder.icon) {
        ShortcutReminder.Icon.KEYBOARD -> KnIcons.keyboard
        ShortcutReminder.Icon.GAMEPAD -> KnIcons.gamepad
        ShortcutReminder.Icon.REMOTE -> KnIcons.remote
    }
    Row(
        modifier.navigationBarsPadding().padding(horizontal = s.dp(16f), vertical = s.dp(18f)).panel(999.dp)
            .padding(horizontal = s.dp(16f), vertical = s.dp(9f)).testTag("rappel-raccourcis"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KnIcon(icon, tint = Kn.frost2, size = 16f)
        Spacer(Modifier.width(s.dp(8f)))
        Body(reminder.text, Modifier.weight(1f, fill = false), size = 14f)
    }
}
