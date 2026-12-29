package fr.leslignesclaires.kybernow

import fr.leslignesclaires.kybernow.core.HomeTitles
import fr.leslignesclaires.kybernow.model.TitleStore
import fr.leslignesclaires.kybernow.ui.home.Shelf
import fr.leslignesclaires.kybernow.ui.home.Title
import fr.leslignesclaires.kybernow.ui.home.TitleSearch
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Les jeux et les apps à l'accueil : ce qui se montre, ce qui attend, ce qui s'oublie. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class TitlesTest {
    private fun view(launch: Boolean = true, shelf: String = "ready") = HomeTitles.of(JSONObject("""{"shelf":"$shelf","can_launch":$launch,"resume":"steam-1","titles":[
        {"id":"steam-1","name":"Épée d’Été","game":true,"source":"steam","source_text":"Steam","favourite":false,"when":"Hier","drawn":{"initials":"ÉÉ","tint":3}},
        {"id":"epic-2","name":"Col de Minuit","game":true,"source":"epic","source_text":"Epic Games","favourite":true}]}"""))

    private class Core(var next: HomeTitles) : TitleStore.Core {
        val forgotten = mutableListOf<String>()
        var opened = emptyList<String>()
        override fun open(directory: File, computers: List<String>) { opened = computers }
        override fun view(computer: String) = next
        override fun forget(computer: String) { synchronized(forgotten) { forgotten += computer } }
    }

    private fun store(core: Core) = TitleStore(CoroutineScope(Dispatchers.Unconfined), core).also { it.open(File("."), listOf("a", "b")) }
    private fun settled(ok: () -> Boolean) { repeat(200) { if (ok()) return; Thread.sleep(10) }; assertTrue(ok()) }

    @Test fun `la copie de l'appareil se montre avant toute reponse, et part avec l'ordinateur`() {
        val core = Core(view())
        val s = store(core)
        settled { s.shelves.value.keys == setOf("a", "b") }
        assertEquals(listOf("a", "b"), core.opened)
        s.plan("a", "steam-1", "Épée d’Été")
        s.keep(listOf("b"))
        assertEquals(setOf("b"), s.shelves.value.keys)
        assertNull(s.planned.value)
        settled { synchronized(core.forgotten) { core.forgotten == listOf("a") } }
        // Une réponse tardive ne le fait pas revenir.
        runBlocking { s.show("a") }
        assertEquals(setOf("b"), s.shelves.value.keys)
    }

    @Test fun `rien a montrer, la rangee s'en va`() {
        val core = Core(view())
        val s = store(core)
        settled { "b" in s.shelves.value }
        core.next = view(shelf = "hidden")
        runBlocking { s.show("a") }
        assertFalse("a" in s.shelves.value)
    }

    @Test fun `un titre garde s'ouvre une fois, a temps, jamais sur un ordinateur prete`() {
        val s = store(Core(view()))
        s.plan("a", "steam-1", "Épée", now = 1_000)
        assertNull(s.takePlan("b", lent = false, now = 2_000))
        assertEquals("steam-1", s.takePlan("a", lent = false, now = 2_000)?.id)
        assertNull(s.takePlan("a", lent = false, now = 2_000))
        s.plan("a", "steam-1", "Épée", now = 1_000)
        assertNull("trop tard", s.takePlan("a", lent = false, now = 1_000 + TitleStore.PATIENCE))
        s.plan("a", "steam-1", "Épée", now = 1_000)
        assertNull("prêté entre-temps", s.takePlan("a", lent = true, now = 2_000))
        assertNull(s.planned.value)
    }

    @Test fun `un invite ne met rien en favori`() {
        val s = store(Core(view(launch = false)))
        settled { "a" in s.shelves.value }
        runBlocking { assertNull(s.favourite("a", "steam-1", null)) }
        assertFalse(s.shelves.value.getValue("a").titles.first { it.id == "steam-1" }.favourite)
    }

    private fun title(id: String, name: String, source: String) = Title(id, name, false, null, source, if (source == "epic") "Epic Games" else "Steam")

    @Test fun `tout voir cherche sans accents, dans l'ordre, par origine`() {
        val l = listOf(title("1", "Épée d’Été", "steam"), title("2", "Col de Minuit", "epic"), title("3", "Protocole 9", "steam"), title("4", "Ｃol géant", "steam"))
        fun found(words: String, source: String = "") = TitleSearch(words, source).found(l).map { it.id }
        assertEquals(listOf("1", "2", "3", "4"), found("  "))
        assertEquals(listOf("1"), found("epee ete"))
        assertEquals(listOf("2", "3", "4"), found("COL"))
        assertEquals(listOf("2"), found("col epic"))
        assertEquals(listOf("3", "4"), found("col", "steam"))
        assertEquals(emptyList<String>(), found("zzz"))
    }

    @Test fun `un invite n'a pas de titre a reprendre`() {
        val l = listOf(title("1", "A", "steam"))
        assertEquals(0, Shelf.Titles(l).first)
        assertEquals(-1, Shelf.Titles(l, opens = false).first)
        assertEquals(-1, Shelf.Titles(l, resumes = false).first)
        assertEquals(-1, Shelf.Titles(emptyList()).first)
    }
}
