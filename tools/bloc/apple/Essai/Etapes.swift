// Les étapes d'une connexion : la liste comme un écran la poserait, et la
// planche des marques à des instants donnés, à comparer aux maquettes.

import SwiftUI
import UniformTypeIdentifiers

struct EtapesView: View {
    let steps: CrystalSteps
    let dark: Bool
    let tint: KN.Tint

    var body: some View {
        CrystalStepsReader(steps) { m in EtapesListe(moment: m, corps: 18) }
            .environment(\.kn, KNPalette(dark: dark, tint: tint, overPicture: true))
    }
}

struct EtapesListe: View {
    let moment: CrystalSteps.Moment
    let corps: CGFloat
    @Environment(\.kn) private var kn

    var body: some View {
        VStack(alignment: .leading, spacing: corps * 1.2) {
            ForEach(moment.rows) { r in
                HStack(spacing: corps * 0.85) {
                    KNStepMark(r, side: corps * KN.StepMark.size)
                    // La clé suffit ici ; une app écrit son texte.
                    VStack(alignment: .leading) {
                        Text(r.labelKey).font(.system(size: corps, weight: r.state == .now ? .semibold : .regular)).foregroundStyle(KNStepMark.ink(r, kn))
                        Text(r.noteKey).font(.system(size: corps * 0.8)).foregroundStyle(kn.textSecond).opacity(r.noteAlpha)
                    }
                }
            }
        }
    }
}

/// Une rangée par teinte et par thème ; dans chacune : à venir, en cours à quatre instants, faite, mouvement réduit. Marques de 60 points.
struct MarquesView: View {
    private static let instants = [0.0, 500, 650, 800]

    private func marques(_ dark: Bool, _ tint: KN.Tint) -> some View {
        // La deuxième étape en cours depuis longtemps, à un multiple de la boucle.
        let vues = Self.instants.map { ms in
            let s = CrystalSteps(.computer)
            _ = s.moment(at: 0)
            s.at(.connecting)
            _ = s.moment(at: 1600)
            return s.moment(at: 3200 + ms)
        }
        let calme = CrystalSteps(.computer, reduced: true)
        let lignes = [vues[0].rows[2]] + vues.map { $0.rows[1] } + [vues[0].rows[0], calme.moment(at: 0).rows[0]]
        return HStack(spacing: 40) { ForEach(lignes.indices, id: \.self) { KNStepMark(lignes[$0], side: 60) } }
            .padding(30)
            .background(KN.color(KN.Colors.background.hex(dark: dark)))
            .environment(\.kn, KNPalette(dark: dark, tint: tint))
    }

    private var planche: some View {
        VStack(spacing: 0) {
            ForEach([true, false], id: \.self) { d in ForEach([KN.Tint.spectre, .glacier, .rubis], id: \.self) { marques(d, $0) } }
        }
    }

    var body: some View {
        planche.task {
            let a = CommandLine.arguments, r = ImageRenderer(content: planche)
            r.scale = 1
            guard let i = a.firstIndex(of: "--marques"), i + 1 < a.count, let image = r.cgImage,
                  let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: a[i + 1]) as CFURL, UTType.png.identifier as CFString, 1, nil) else { exit(1) }
            CGImageDestinationAddImage(d, image, nil)
            exit(CGImageDestinationFinalize(d) ? 0 : 1)
        }
    }
}
