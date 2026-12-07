
    // MARK: - Captures de Google Play (ajoutées à la copie par scripts/play-store-captures/shoot.sh)
    //
    // Les vrais écrans de l'app, avec les données de démonstration ci-dessus, mais les ordinateurs
    // de la fiche (« Tour du bureau », « Atelier ») et un vrai bureau Windows à la place de la fausse image.
    // Sortie : screenshots/play/<appareil>/<langue>/<n>.png.

    /** Une capture Windows de brand/app-store/source/windows, ramenée à 2560 px de large au plus. */
    private fun win(path: String): Bitmap {
        val img = android.graphics.BitmapFactory.decodeFile("@WINDOWS@/$path") ?: error("illisible : $path")
        if (img.width <= 2560) return img
        return Bitmap.createScaledBitmap(img, 2560, img.height * 2560 / img.width, true)
    }

    private val tour = atelier.copy(name = "Tour du bureau", user = "camille")
    private val atelierPlay = portable.copy(name = "Atelier", user = "camille", address = "192.168.1.31")

    private fun playHome(form: FormFactor, lang: String, away: Boolean = false) = home(
        form,
        hosts = listOf(tour, atelierPlay),
        status = mapOf("a" to HostStatus(true, info(name = "TOUR-DU-BUREAU"), away = away), "b" to HostStatus(false)),
    ).copy(
        images = mapOf("a" to win("tv-jeu-4.png").asImageBitmap(), "b" to win("$lang/ipad-notes.png").asImageBitmap()),
        announced = emptyList(),
    )

    private fun playSession(tv: Boolean, setup: SessionUi.() -> Unit = {}) = session(tv, title = "Tour du bureau", setup = setup)

    /** Une capture par langue, dans screenshots/play/<appareil>/<langue>/<n>.png. */
    private fun play(device: String, n: Int, form: FormFactor, content: @Composable (String) -> Unit) {
        for (lang in listOf("fr", "en")) {
            RuntimeEnvironment.setQualifiers("+$lang")
            captureRoboImage("screenshots/play/$device/$lang/$n.png") { KnTheme(form, motion = false) { content(lang) } }
        }
    }

    @Composable
    private fun Shown(ui: SessionUi, image: Bitmap, top: Boolean = false) {
        Box(Modifier.fillMaxSize()) {
            // Une image d'une autre proportion que l'écran est recadrée (au centre, ou en haut pour garder un titre).
            Image(
                image.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop,
                alignment = if (top) androidx.compose.ui.Alignment.TopCenter else androidx.compose.ui.Alignment.Center,
            )
            SessionOverlay(ui)
        }
    }

    @Test @Config(qualifiers = "w914dp-h411dp-land-xxhdpi")
    fun playPhoneLand() {
        play("telephone", 1, FormFactor.PHONE) { l -> Shown(playSession(false), win("$l/iphone-bureau.png")) }
        play("telephone", 2, FormFactor.PHONE) { Shown(playSession(false) { padShown = true; pressing() }, win("iphone-jeu-@JEU_PHONE@.png")) }
        play("telephone", 3, FormFactor.PHONE) { l -> Shown(playSession(false) { barOpen = true }, win("$l/iphone-bureau.png")) }
    }

    @Test @Config(qualifiers = "w411dp-h914dp-port-xxhdpi")
    fun playPhonePortrait() {
        play("telephone", 4, FormFactor.PHONE) { l -> HomeContent(playHome(FormFactor.PHONE, l), noActions) }
        play("telephone", 5, FormFactor.PHONE) { l -> HomeContent(playHome(FormFactor.PHONE, l, away = true), noActions) }
        play("telephone", 6, FormFactor.PHONE) { HostSettingsContent(settings(FormFactor.PHONE, host = tour), settingsActions) }
    }

    private fun tabletShots(device: String) {
        play(device, 1, FormFactor.TABLET) { l -> Shown(playSession(false), win("$l/tv-bureau.png")) }
        play(device, 2, FormFactor.TABLET) { l -> Shown(playSession(false), win("$l/ipad-document.png")) }
        play(device, 3, FormFactor.TABLET) { l -> Shown(playSession(false), win("$l/ipad-dessin.png"), top = true) }
        play(device, 4, FormFactor.TABLET) { l -> Shown(playSession(false), win("$l/ipad-notes.png"), top = true) }
        play(device, 5, FormFactor.TABLET) { Shown(playSession(false), win("ipad-jeu-@JEU_TABLET@.png")) }
        play(device, 6, FormFactor.TABLET) { HostSettingsContent(settings(FormFactor.TABLET, host = tour), settingsActions) }
        play(device, 7, FormFactor.TABLET) { l -> HomeContent(playHome(FormFactor.TABLET, l), noActions) }
    }

    @Test @Config(qualifiers = "w960dp-h600dp-land-xhdpi")
    fun playTablet7() = tabletShots("tablette-7")

    @Test @Config(qualifiers = "w1280dp-h800dp-land-xhdpi")
    fun playTablet10() = tabletShots("tablette-10")

    @Test @Config(qualifiers = TV)
    fun playTv() {
        play("tv", 1, FormFactor.TV) { l -> HomeContent(playHome(FormFactor.TV, l), noActions) }
        play("tv", 2, FormFactor.TV) { Shown(playSession(true) { menuOpen = true }, win("tv-jeu-@JEU_TV@.png")) }
        play("tv", 3, FormFactor.TV) {
            GamepadsContent(pads, PadLive(1, setOf(Pad.A, Pad.L1), PadAxes(18000, -9000, 0, 0, 23000, 0, 0, 0)), { _, _ -> }, {})
        }
        play("tv", 4, FormFactor.TV) { HostSettingsContent(settings(FormFactor.TV, host = tour), settingsActions) }
        play("tv", 5, FormFactor.TV) { l -> Shown(playSession(true), win("$l/tv-bureau-pointeur.png")) }
    }
}
