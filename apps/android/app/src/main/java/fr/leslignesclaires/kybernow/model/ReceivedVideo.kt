package fr.leslignesclaires.kybernow.model

import java.io.File

/** Ce qu'on garde d'une vidéo reçue : un `.mp4`, et rien d'autre. Son nom vient de l'ordinateur ; son contenu aussi. */
object ReceivedVideo {
    /** Un nom de fichier seul, sans dossier, visible, en `.mp4`. */
    fun name(n: String) = n.endsWith(".mp4", ignoreCase = true) && !n.startsWith('.') && n.none { it in "/\\:" || it.isISOControl() || it in '\u202A'..'\u202E' || it in '\u2066'..'\u2069' }

    /** Les premiers octets d'un MP4 : une boîte `ftyp`. */
    fun content(f: File): Boolean = runCatching {
        f.inputStream().use { s -> val head = ByteArray(8); var n = 0; while (n < 8) { val r = s.read(head, n, 8 - n); if (r < 0) return false; n += r }; String(head, 4, 4, Charsets.US_ASCII) == "ftyp" }
    }.getOrDefault(false)
}
