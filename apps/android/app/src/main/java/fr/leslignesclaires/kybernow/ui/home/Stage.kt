package fr.leslignesclaires.kybernow.ui.home

import android.graphics.Bitmap
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.ImageBitmap
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.Dot

/*
 * Ce que l'accueil montre, sans rien savoir de l'app : une même suite d'ordinateurs pour le téléphone, la tablette et la
 * télé. `HomeFacts.kt` la tire du vrai modèle, la vitrine la tire du même modèle rempli avec les données des maquettes.
 */

/**
 * Un jeu ou une app d'un ordinateur (docs/titres.md). Sa jaquette : [cover] (vitrine), sinon [file] ou [data] (un prêt), lue
 * hors du fil de l'interface ; sans image, [initials] sur le dégradé [from] → [to] que donne le cœur.
 */
@Immutable data class Title(
    val id: String, val name: String, val app: Boolean, val cover: ImageBitmap?, val source: String, val sourceName: String, val favorite: Boolean = false, val played: String = "", val wide: ImageBitmap? = null,
    val file: java.io.File? = null, val data: String? = null, val initials: String = "", val from: Int = 0, val to: Int = 0,
)

/** La rangée des titres. */
sealed interface Shelf {
    data object Reading : Shelf
    data object Empty : Shelf
    /**
     * Dans l'ordre de l'accueil. [resumes] : le premier se reprend (« Reprendre »). [opens] : faux pour un invité, qui les
     * voit sans les ouvrir, et pour un ordinateur prêté ([lent]) ; [why] le dit. [note] : des titres sont laissés de côté.
     */
    @Immutable data class Titles(val list: List<Title>, val resumes: Boolean = true, val opens: Boolean = true, val note: String = "", val lent: Boolean = false, val why: String = "") : Shelf {
        /** Le rang de celui qui se montre en grand, ou −1. */
        val first get() = if (resumes && (opens || lent) && list.isNotEmpty()) 0 else -1
    }
}

/** Un réveil en cours, ou resté sans réponse. */
sealed interface WakeNote {
    /** Demande partie : [by], l'ordinateur qui l'a envoyée, ou cet appareil. */
    data class Asked(val by: String?, val opens: String? = null) : WakeNote
    /** [text] : la phrase entière du cœur, quand la demande est partie de cet appareil. */
    data class Silent(val by: String?, val text: String = "") : WakeNote
}

/** Un bouton de l'accueil. [plain] : à la place du bouton principal, sans son aplat (« Ne plus attendre »). */
@Immutable data class StageAct(val title: String, val icon: String? = null, val enabled: Boolean = true, val plain: Boolean = false, val go: () -> Unit)

/** Un ordinateur, un ordinateur prêté ou une console, tel que l'accueil le montre. */
@Immutable data class StageItem(
    val id: String, val name: String,
    /** « Windows 11 Pro » ; vide : rien. */
    val system: String = "",
    val tint: KnTokens.Tint = KnTokens.Tint.Spectre,
    val alive: Boolean = true,
    val dot: Dot = Dot.On,
    val state: String,
    /** Une ou deux lignes sous l'état ; `\n` sépare deux phrases qui ne se mêlent pas. */
    val note: String = "",
    val wake: WakeNote? = null,
    /** Ce qui s'ajoute à l'état dans la rangée des autres : « Mise à jour ». */
    val tag: String = "",
    /** Un appui long sur le second bouton : ce que l'ordinateur permet en plus (« Regarder »). */
    val more: List<StageAct> = emptyList(),
    /** La dernière image de l'ordinateur. */
    val picture: Bitmap? = null,
    /** La même en petit, quand elle existe déjà : vignettes. */
    val thumb: Bitmap? = null,
    /** Le profil pris (rang dans la rangée), ou −1 : « Personnalisé ». `null` : pas de choix (console, prêt). */
    val profile: Int? = 0,
    val primary: StageAct? = null,
    val second: StageAct? = null,
    /** Une autre façon d'ouvrir, moins douce que [primary] : « Reprendre la main » à côté de « Reprendre ici ». */
    val also: StageAct? = null,
    val shelf: Shelf? = null,
    /** L'ordinateur d'un ami, prêté ou partagé : ni favoris, ni « Tout voir ». */
    val friend: Boolean = false,
    /** Une console : une stèle, en Rubis. */
    val console: Boolean = false,
) {
    /** [note] dit plus que l'affichage : à montrer même où la place manque. */
    val telling get() = note.isNotEmpty() && (friend || console || dot != Dot.On)
}
