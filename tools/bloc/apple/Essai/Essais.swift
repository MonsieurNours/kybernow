// Ce que le moteur garantit à une app, vérifié sur la vraie vue. Une ligne par
// garantie ; « ECHEC » si elle ne tient pas.

import KyberNowBlock
import SwiftUI

struct EssaisView: View {
    @State private var blocks: [CrystalBlock] = []

    var body: some View {
        ZStack { Color.black; ForEach(blocks.indices, id: \.self) { CrystalBlockSurface(blocks[$0]) } }
            .task { await run() }
    }

    private static let entree: CGImage? = CrystalBlockLibrary.image("entree") { Bundle.main.url(forResource: $0, withExtension: "webp") }

    @MainActor private func run() async {
        setvbuf(stdout, nil, _IOLBF, 0)
        var phases: [CrystalBlock.Phase] = []
        func dit(_ nom: String, _ ok: Bool, _ plus: String = "") { print("ESSAI \(ok ? "ok   " : "ECHEC") \(nom)\(plus.isEmpty ? "" : " : \(plus)")") }
        func dort(_ ms: Int) async { try? await Task.sleep(for: .milliseconds(ms)) }
        func attend(_ p: CrystalBlock.Phase, _ ms: Int = 3000) async -> Bool {
            for _ in 0 ..< ms / 10 { if phases.last == p { return true }; await dort(10) }
            return false
        }
        func neuf(_ side: Double = 300, montre: Bool = true, _ assets: CrystalBlockLibrary.Assets? = nil) -> CrystalBlock {
            phases = []
            let b = assets.map { CrystalBlock(place: .init(x: 300, y: 300, side: side), assets: $0) } ?? CrystalBlock(place: .init(x: 300, y: 300, side: side))
            b.onPhase = { phases.append($0) }
            blocks = montre ? [b] : []
            return b
        }
        /// Attend que le fil du bloc ait tout fait, et y lit une valeur.
        func lit<T>(_ f: @escaping () -> T) async -> T { await withCheckedContinuation { c in CrystalBlockClock.shared.perform { c.resume(returning: f()) } } }

        devant()
        await dort(300)
        // 1. Le tout premier lancement : un programme que le système n'a jamais compilé.
        CrystalBlockLibrary.source = BlockProgram.source + "\n// \(UUID())\n"
        var t = CACurrentMediaTime()
        var b = neuf()
        let init0 = (CACurrentMediaTime() - t) * 1000
        t = CACurrentMediaTime()
        _ = await lit { 0 }
        dit("créer un bloc ne retient pas l'interface", init0 < 8, String(format: "%.1f ms ; compilation, sur son fil : %.0f ms", init0, (CACurrentMediaTime() - t) * 1000))

        // Une connexion ordinaire, vidéo prête avant l'ouverture.
        b.setPicture(Self.entree)
        b.videoReady()
        b.open()
        dit("vidéo prête avant l'ouverture", await attend(.gone), "\(phases)")
        // 6. Pendant la session, plus rien dans l'arbre des couches.
        dit("la surface a quitté l'écran", await lit { b.layer.isHidden && (b.layer.sublayers ?? []).isEmpty })
        // 11. Au retour, opaque seulement une fois pleine.
        var translucide = 0, faux = 0
        b.onFrame = { f in
            guard let o = (b.layer.sublayers?.first as? CAMetalLayer)?.isOpaque else { return }   // au passage à la vidéo : une couche ordinaire
            if f.cover < 1 { translucide += 1; if o { faux += 1 } }
        }
        b.close()
        dit("le retour va au repos", await attend(.rest))
        b.open()
        _ = await attend(.inside)
        b.videoReady()
        _ = await attend(.handing)
        await dort(120)
        b.close()
        _ = await attend(.rest)
        dit("jamais opaque quand elle est transparente", translucide > 5 && faux == 0, "\(translucide) images transparentes, \(faux) fausses")
        b.onFrame = nil

        // 5. L'ordre des appels : fermer juste après avoir donné une image.
        b.open(); b.videoReady()
        _ = await attend(.gone)
        var tailles: [Float] = []
        b.onFrame = { tailles.append($0.n.28) }
        b.setPicture(CrystalBlockLibrary.image("g-nuit") { Bundle.main.url(forResource: $0, withExtension: "webp") })
        b.close()
        _ = await attend(.rest)
        dit("l'image d'abord, la fermeture ensuite", !tailles.isEmpty && tailles.allSatisfy { $0 == 960 }, "\(Set(tailles))")
        b.onFrame = nil

        // 2. Les pannes. Une autre bibliothèque : celle de l'app est gardée par le bloc d'avant.
        // Plus aucun bloc qui garde la bibliothèque d'avant : une vignette n'en a pas.
        blocks = []
        b = neuf(42)
        await dort(300)
        b = neuf { _ in nil }
        b.setPicture(Self.entree)
        b.open(); b.videoReady()
        var ok = await attend(.gone)
        b.close()
        if ok { ok = await attend(.rest) }
        let sans = await lit { b.engine == nil }
        dit("textures introuvables : la connexion passe", ok && sans, "\(phases)")
        blocks = []
        await dort(100)
        b = neuf(montre: false)
        b.open(); b.videoReady()
        dit("vue jamais posée : la connexion passe", await attend(.gone), "\(phases)")

        // Un démarrage demandé avant que la vue soit posée attend d'être vu : sa première image est celle du système.
        b = neuf(montre: false)
        b.startup(.normal, from: .init(x: 400, y: 200, side: 150), to: .init(x: 200, y: 200, side: 300))
        await dort(500)
        var premieres: [(UInt8, Float)] = []
        b.onFrame = { premieres.append(($0.program, $0.n.7)) }
        blocks = [b]
        await dort(900)
        dit("le démarrage attend d'être vu", premieres.first.map { $0.0 == 1 && $0.1 == 0 } ?? false && premieres.count > 40, "\(premieres.count) images")

        // 12. Un moteur pour toute l'app ; des vignettes sans moteur ; la mémoire rendue.
        let plusieurs = (0 ..< 12).map { CrystalBlock(place: .init(x: 40 + Double($0) * 50, y: 200, side: 120)) }
        blocks = plusieurs
        await dort(300)
        let moteurs = await lit { Set(plusieurs.compactMap { $0.engine.map { ObjectIdentifier($0.library) } }).count }
        dit("douze blocs, une bibliothèque", moteurs == 1, "\(moteurs)")
        let vignette = CrystalBlock(place: .init(x: 21, y: 21, side: 42))
        dit("une vignette n'a pas de moteur", await lit { vignette.engine == nil })
        // Créé à zéro avant la mise en page, puis agrandi : un moteur, une surface, le bloc vivant.
        let petit = CrystalBlock(place: .init(x: 0, y: 0, side: 0))
        petit.setPicture(Self.entree)
        blocks.append(petit)
        await dort(200)
        let avant = await lit { petit.engine == nil }
        var vues: [UInt8] = []
        petit.onFrame = { vues.append($0.program) }
        petit.move(to: .init(x: 300, y: 200, side: 200), ms: 200)
        await dort(500)
        let vivant = await lit { petit.engine != nil && (petit.layer.sublayers ?? []).count == 1 && petit.layer.sublayers?.first is CAMetalLayer }
        dit("créé à zéro, agrandi : vivant", avant && vivant && vues.last == 0 && vues.count > 10, "\(vues.count) images")
        petit.onFrame = nil
        let apres = await lit { () -> Int in plusieurs[0].engine?.library.trim(); return plusieurs[0].engine?.library.textures.count ?? -1 }
        plusieurs[0].setAlive(false)
        await dort(300)
        let relues = await lit { plusieurs[0].engine?.library.textures.count ?? -1 }
        dit("textures rendues, puis relues", apres == 0 && relues == 6, "\(apres), \(relues)")

        #if canImport(AppKit)
        // Deux fenêtres, dont l'une n'obtient plus de surface, comme cachée au mauvais moment : ses trois surfaces sont
        // confisquées, chaque demande attend une seconde. L'autre ne le sent pas.
        blocks = []
        let autre = CrystalBlock(place: .init(x: 200, y: 150, side: 200)), fenetre = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 400, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
        fenetre.isReleasedWhenClosed = false
        fenetre.contentView = CrystalBlockView(autre)
        fenetre.level = .floating
        fenetre.orderFrontRegardless()
        autre.setPicture(Self.entree)
        b = neuf()
        b.setPicture(Self.entree)
        await dort(600)
        var instants: [Double] = []
        b.onFrame = { _ in instants.append(CACurrentMediaTime()) }
        let bouge = Task { @MainActor in for i in 0 ..< 400 { autre.lean(x: sin(Double(i) / 5), y: 0, now: true); try? await Task.sleep(for: .milliseconds(5)) } }
        b.open()
        await dort(150)
        let prises = await Task.detached { (0 ..< 3).compactMap { _ in (autre.layer.sublayers?.first as? CAMetalLayer)?.nextDrawable() } }.value
        _ = await attend(.inside)
        let pire = zip(instants.dropFirst(), instants).map { ($0 - $1) * 1000 }.max() ?? 999
        dit("une fenêtre cachée ne retient pas les autres blocs", pire < 60 && !prises.isEmpty, String(format: "%d images, écart au plus %.0f ms, %d surfaces prises", instants.count, pire, prises.count))
        bouge.cancel()
        fenetre.close()
        b.onFrame = nil

        // Une connexion : les étapes mènent le trait et la lueur ; l'image n'attend pas l'affichage.
        b = neuf()
        b.setPicture(Self.entree)
        await dort(500)
        let etapes = CrystalSteps(.computer, block: b)
        var trait: Float = 0, lueur: Float = 0, dessins = 0, annonces: [Int] = []
        b.onFrame = { trait = $0.n.5; lueur = $0.n.33; dessins += 1 }
        etapes.onStep = { annonces.append($0.current) }
        let suivi = NSHostingController(rootView: CrystalStepsReader(etapes) { m in EtapesListe(moment: m, corps: 18) })
        let carte = NSWindow(contentViewController: suivi)
        carte.isReleasedWhenClosed = false
        carte.level = .floating
        carte.orderFrontRegardless()
        etapes.at(.firstImages)
        await dort(1200)
        dit("les étapes mènent le trait et la lueur", annonces == [0, 1, 2] && abs(trait - 2.0 / 3) < 0.001 && lueur == 1, "\(annonces), trait \(trait), lueur \(lueur)")
        // Fenêtre cachée : plus rien ne se dessine, ni le bloc ni les marques.
        let fenetreDuBloc = NSApp.windows.first { $0 !== carte && $0.isVisible }
        fenetreDuBloc?.orderOut(nil)
        await dort(400)
        dessins = 0
        await dort(1000)
        let caches = dessins
        fenetreDuBloc?.orderFrontRegardless()
        await dort(600)
        dit("fenêtre cachée : la lueur ne se dessine pas", caches == 0 && dessins > 5, "\(caches) images cachée, \(dessins) au retour")
        b.videoReady()
        etapes.picture()
        b.open()
        let debut = CACurrentMediaTime()
        let ouvert = await attend(.opening)
        let attendu = (CACurrentMediaTime() - debut) * 1000
        dit("l'image coupe court aux étapes", ouvert && attendu < 220, String(format: "ouverture après %.0f ms", attendu))
        _ = await attend(.gone)
        dit("la session n'a plus ni lueur ni étape à dessiner", lueur == 0 && !etapes.moving)
        // Neuf secondes sur la même étape : la phrase vient, la lumière passe toujours, et rien ne s'emballe.
        b.close()
        _ = await attend(.rest)
        let lente = CrystalSteps(.computer, block: b)
        var marques = 0, eclaires = 0, phrase = 0.0
        suivi.rootView = CrystalStepsReader(lente) { m in
            marques += 1
            if m.rows[0].light.to > m.rows[0].light.from { eclaires += 1 }
            phrase = m.rows[0].noteAlpha
            return EtapesListe(moment: m, corps: 18)
        }
        await dort(7000)
        let avantPhrase = phrase
        eclaires = 0
        await dort(2000)
        dit("neuf secondes : la phrase vient, sans emballement", avantPhrase == 0 && phrase == 1 && eclaires > 20 && marques < 9 * 130, "\(marques) dessins, \(eclaires) éclairés les deux dernières secondes")
        // Annuler pendant que l'écran se dessine encore : la lueur s'éteint et ne revient pas.
        lente.at(.firstImages)
        lente.stop()
        b.close()
        await dort(1500)
        dessins = 0
        marques = 0
        await dort(1000)
        dit("annuler éteint la lueur pour de bon", lueur == 0 && trait == 0 && dessins == 0 && marques == 0, "\(dessins) images du bloc, \(marques) des marques")
        // Mouvement réduit : quelques dessins, puis le silence jusqu'à la phrase.
        let calme = CrystalSteps(.computer, reduced: true)
        marques = 0
        suivi.rootView = CrystalStepsReader(calme) { m in
            marques += 1
            return EtapesListe(moment: m, corps: 18)
        }
        await dort(400)
        calme.setReduced(true)   // la vue a suivi le réglage du Mac ; l'essai l'impose
        await dort(400)
        marques = 0
        await dort(2000)
        dit("mouvement réduit : pas de boucle", marques == 0, "\(marques) dessins en deux secondes")
        carte.close()
        b.onFrame = nil

        #endif

        // 10. Mouvement réduit, au retour d'une session.
        blocks = []
        b = neuf()
        b.setPicture(Self.entree)
        await dort(300)
        b.setReduced(true)
        b.open(); b.videoReady()
        _ = await attend(.gone)
        var fondu: [Float] = []
        b.onFrame = { fondu.append($0.fade) }
        b.close()
        _ = await attend(.rest)
        let n = fondu.filter { $0 > 0 && $0 < 1 }.count
        dit("retour en mouvement réduit : un fondu", n > 8, "\(n) images")
        print("ESSAI fin")
        exit(0)
    }
}
