// L'écran d'essai du bloc : tout ce qu'un écran de l'app lui demandera, à la
// main, et la mesure de ce qu'il coûte. Jamais dans une app livrée.
//
// `--mesure` joue une suite de gestes et écrit ses chiffres dans la sortie.
// `--essais` vérifie ce que le moteur garantit (Essais.swift).
// `--marques <fichier.png>` photographie les marques d'étape, à des instants donnés (Etapes.swift).
// `--latence` mesure ce que le bloc coûte à une vidéo sous lui (Latence.swift, Mac).

import KyberNowBlock
import SwiftUI

@main
struct EssaiApp: App {
    var body: some Scene {
        WindowGroup {
            if CommandLine.arguments.contains("--essais") { EssaisView() } else if CommandLine.arguments.contains("--latence") { LatenceView() } else if CommandLine.arguments.contains("--marques") { MarquesView() } else { Essai() }
        }
    }
}

/// Une fenêtre recouverte est ralentie par le système : au premier plan le temps des mesures.
@MainActor func devant() {
    #if canImport(AppKit)
    for w in NSApp.windows { w.level = .floating; w.orderFrontRegardless() }
    #endif
}

/// Le coût du bloc : images par seconde, plus long écart entre deux images, temps de la carte.
final class Compteur: ObservableObject {
    @Published var texte = "…"
    private let lock = NSLock()
    private var temps: [Double] = [], rendus: [Double] = []
    private var total = 0

    func image() { lock.withLock { temps.append(CACurrentMediaTime() * 1000); total += 1 } }
    func rendu(_ ms: Double) { lock.withLock { rendus.append(ms) } }
    func vide() { lock.withLock { temps = []; rendus = []; total = 0 } }

    func lit() -> String {
        lock.withLock {
            guard temps.count > 2 else { return "\(total) image(s) dessinée(s)" }
            let e = zip(temps.dropFirst(), temps).map(-).sorted(), r = rendus.sorted()
            func a(_ l: [Double], _ p: Double) -> Double { l.isEmpty ? 0 : l[min(l.count - 1, Int(Double(l.count) * p))] }
            return String(format: "%d images, %.0f/s ; écart médian %.1f ms, 99 %% sous %.1f, au plus %.1f ; carte %.2f ms, au plus %.2f",
                          temps.count, 1000 / a(e, 0.5), a(e, 0.5), a(e, 0.99), e.last!, a(r, 0.5), r.last ?? 0)
        }
    }
}

struct Essai: View {
    @StateObject private var compteur = Compteur()
    @State private var block: CrystalBlock?
    @State private var phase = CrystalBlock.Phase.rest
    @State private var sombre = true
    @State private var glacier = false
    @State private var stele = false
    @State private var enLigne = true
    @State private var image = true
    @State private var images = false
    @State private var calme = false
    @State private var part = 1.0
    @State private var bandes = false
    @State private var video = false
    @State private var taille = CGSize.zero
    @State private var etapes: CrystalSteps?
    @State private var pas = 0

    private var place: CrystalBlock.Place {
        let k = min(taille.width / 1280, taille.height / 800)
        return taille.width < taille.height ? .init(x: taille.width / 2, y: taille.height * 0.26, side: taille.width * 0.5) : .init(x: 232 * k * 1.2, y: 250 * k * 1.1, side: (stele ? 430 : 318) * k)
    }

    private static let entree: CGImage? = Bundle.main.url(forResource: "entree", withExtension: "webp")
        .flatMap { CGImageSourceCreateWithURL($0 as CFURL, nil) }.flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }

    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .bottom) {
                // La « vidéo » : la même image, dans la zone où la session la montrerait.
                Color.black
                if video, let i = Self.entree { Image(decorative: i, scale: 1).resizable().aspectRatio(contentMode: .fit).hueRotation(.degrees(video && bandes ? 40 : 0)) }
                if let block { CrystalBlockSurface(block, pointer: !CommandLine.arguments.contains("--mesure")) }
                if let etapes { EtapesView(steps: etapes, dark: sombre, tint: stele ? .rubis : glacier ? .glacier : .spectre).position(x: place.x + place.side * 1.3, y: place.y) }
                commandes.padding(12).background(.black.opacity(0.55), in: RoundedRectangle(cornerRadius: 14)).foregroundStyle(.white).padding()
            }
            .ignoresSafeArea()
            .onAppear {
                taille = g.size
                let b = CrystalBlock(place: place)
                b.onPhase = { phase = $0; if $0 == .rest { video = false } }
                b.onFrame = { _ in compteur.image() }
                b.onRender = { compteur.rendu($0) }
                b.setPicture(Self.entree)
                block = b
                if CommandLine.arguments.contains("--mesure") { Task { await mesure(b) } }
            }
            .onChange(of: g.size) { taille = g.size; block?.setPlace(place) }
        }
    }

    private var commandes: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("\(String(describing: phase)) — \(compteur.texte)").font(.caption.monospacedDigit())
            HStack {
                Button("Étape") { etape() }
                Button("Ouvrir") { compteur.vide(); etapes?.picture(); etapes = nil; pas = 0; block?.open(); note() }
                Button("Vidéo prête") { video = true; block?.videoReady() }
                Button("Fermer") { compteur.vide(); etapes = nil; pas = 0; block?.close(); note() }
                Button("Démarrage") { block?.startup(.normal, from: .init(x: taille.width / 2, y: taille.height / 2, side: 217), to: place) }
            }
            HStack {
                bascule("Sombre", $sombre) { block?.setDark($0) }
                bascule("Glacier", $glacier) { _ in apparence() }
                bascule("Stèle", $stele) { _ in apparence(); block?.move(to: place, ms: 340) }
                bascule("En ligne", $enLigne) { block?.setAlive($0) }
                bascule("Image", $image) { block?.setPicture($0 ? Self.entree : nil) }
            }
            HStack {
                bascule("En images", $images) { block?.setPictures($0) }
                bascule("Mouvement réduit", $calme) { block?.setReduced($0) }
                bascule("Bandes noires", $bandes) { block?.setStage($0 ? CGRect(origin: .zero, size: taille) : nil) }
                bascule("À moitié installé", Binding(get: { part < 1 }, set: { part = $0 ? 0.5 : 1 })) { block?.setPart($0 ? 0.5 : 1) }
                CrystalBlockImage(tint: glacier ? .glacier : .spectre, alive: enLigne, side: 40)
                CrystalBlockImage(shape: .stele, alive: enLigne, side: 40)
            }
        }
        .font(.caption)
    }

    private func bascule(_ nom: String, _ v: Binding<Bool>, _ fait: @escaping (Bool) -> Void) -> some View {
        Button("\(v.wrappedValue ? "●" : "○") \(nom)") { v.wrappedValue.toggle(); fait(v.wrappedValue) }
    }

    /// À chaque appui, l'étape suivante ; après la dernière, la Station redémarre, puis tout reprend.
    private func etape() {
        if etapes == nil { etapes = CrystalSteps(stele ? .consoleAsleep : .computer, block: block) } else { pas = (pas + 1) % 4 }
        etapes?.at(CrystalSteps.Stage(rawValue: UInt8(pas))!)
    }

    private func apparence() { block?.setLook(stele ? .stele : .block, stele ? .rubis : glacier ? .glacier : .spectre) }
    private func note() { Task { try? await Task.sleep(for: .seconds(1.3)); compteur.texte = compteur.lit() } }

    /// Repos, ouverture, dedans, vidéo, retour : ce que chacun coûte.
    @MainActor private func mesure(_ b: CrystalBlock) async {
        func dort(_ s: Double) async { try? await Task.sleep(for: .seconds(s)) }
        func processeur() -> Double { var u = rusage(); getrusage(RUSAGE_SELF, &u); return Double(u.ru_utime.tv_sec + u.ru_stime.tv_sec) * 1000 + Double(u.ru_utime.tv_usec + u.ru_stime.tv_usec) / 1000 }
        func etape(_ nom: String, _ s: Double, _ geste: () -> Void) async {
            compteur.vide()
            let c = processeur()
            geste()
            await dort(s)
            print("MESURE \(nom) : \(compteur.lit()) ; processeur \(String(format: "%.1f", (processeur() - c) / s / 10)) %")
        }
        devant()
        await dort(2)
        await etape("repos", 5) {}
        await etape("ouverture", 1.2) { b.open() }
        await etape("dans l'image", 3) {}
        video = true
        await etape("passage à la vidéo", 1) { b.videoReady() }
        await etape("pendant la session", 3) {}
        await etape("fermeture", 1.2) { b.close() }
        await etape("pointeur", 1) { for i in 0 ..< 60 { let x = Double(i) * 12; DispatchQueue.main.asyncAfter(deadline: .now() + Double(i) / 60) { b.pointer(CGPoint(x: x, y: 200)) } } }
        await dort(1)
        // Le fil de l'interface figé 400 ms en pleine ouverture : le bloc ne doit pas le sentir.
        await etape("ouverture, interface figée 400 ms", 1.4) { b.open(); DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { Thread.sleep(forTimeInterval: 0.4) } }
        print("MESURE fin")
        exit(0)
    }
}
