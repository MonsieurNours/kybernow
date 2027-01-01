// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
//
// Jetons de KyberNow 0.90 pour les apps Apple (Mac, iPhone, iPad, Apple TV, Station Mac).
// Le calcul des gestes est dans le cœur (kybernow_rules::motion, docs/mouvement.md) ;
// ici, les durées et les courbes à donner à SwiftUI ou à Core Animation.

import CoreText
import SwiftUI
#if canImport(AppKit)
import AppKit
#else
import UIKit
#endif

enum KN {
    /// Une couleur et ses deux thèmes. `color` suit l'apparence de la vue ; `fixed` impose la sienne (session, télé).
    struct Shade: Sendable, Equatable {
        let light: UInt32, dark: UInt32
        func hex(dark isDark: Bool) -> UInt32 { isDark ? dark : light }
        func fixed(dark isDark: Bool) -> Color { KN.color(hex(dark: isDark)) }
        var color: Color {
            #if canImport(AppKit)
            Color(nsColor: NSColor(name: nil) { KN.native(hex(dark: $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua)) })
            #else
            Color(uiColor: UIColor { KN.native(hex(dark: $0.userInterfaceStyle == .dark)) })
            #endif
        }
    }
    static func color(_ hex: UInt32, _ alpha: Double = 1) -> Color {
        Color(.sRGB, red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255, opacity: alpha)
    }
    #if canImport(AppKit)
    static func native(_ hex: UInt32) -> NSColor { NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1) }
    #else
    static func native(_ hex: UInt32) -> UIColor { UIColor(red: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1) }
    #endif

    /// Couleurs communes aux deux teintes.
    enum Colors {
        /// Fond de l'app
        static let background = Shade(light: 0xF2F5F6, dark: 0x05070A)
        /// Bande, champ, groupe de choix
        static let band = Shade(light: 0xE8EDEF, dark: 0x090D12)
        /// Dalle, panneau
        static let surface = Shade(light: 0xFFFFFF, dark: 0x0E141A)
        /// Tuile de code, surface posée sur une autre
        static let relief = Shade(light: 0xF6F8F9, dark: 0x141B23)
        /// Choix actif d'un groupe (style.css le force au blanc en clair)
        static let choiceActive = Shade(light: 0xFFFFFF, dark: 0x141B23)
        /// Trait fin, bord de dalle, fond d'étiquette de logo
        static let line = Shade(light: 0xD8E0E4, dark: 0x1E2832)
        /// Bord de bouton, de champ
        static let lineStrong = Shade(light: 0xC3CED4, dark: 0x2B3742)
        /// Texte
        static let text = Shade(light: 0x0B1117, dark: 0xE3EDF0)
        /// Texte secondaire, texte d'étiquette de logo
        static let textSecond = Shade(light: 0x2F3B45, dark: 0xB4C2C9)
        /// Texte discret, choix inactif
        static let muted = Shade(light: 0x55636E, dark: 0x8A99A3)
        /// Bouton éteint, contour d'un état éteint
        static let faint = Shade(light: 0x74828D, dark: 0x65737E)
        /// En ligne
        static let ok = Shade(light: 0x138A4E, dark: 0x4CD68A)
        /// Attention
        static let warn = Shade(light: 0xA86A00, dark: 0xF5B841)
        /// Erreur
        static let bad = Shade(light: 0xC93A3A, dark: 0xFF6B6B)
        /// Moitié de plâtre du symbole
        static let plaster = Shade(light: 0xB9C4CA, dark: 0xE3EDF0)
    }

    /// La teinte du cristal, choisie pour chaque ordinateur.
    enum Tint: String, CaseIterable, Codable, Sendable {
        case spectre, glacier, rubis
        /// Celles que l'on propose pour un ordinateur ; les autres sont réservées aux consoles.
        static let choices: [Tint] = [.spectre, .glacier]
        /// Lien, focus, repère
        var accent: Shade {
            switch self {
            case .spectre: Shade(light: 0x5340E6, dark: 0x9A8CFF)
            case .glacier: Shade(light: 0x08779E, dark: 0x5CC8E8)
            case .rubis: Shade(light: 0xB3286E, dark: 0xFF8FC2)
            }
        }
        /// Bouton principal, interrupteur allumé
        var fill: Shade {
            switch self {
            case .spectre: Shade(light: 0x5340E6, dark: 0x6D5BFF)
            case .glacier: Shade(light: 0x08779E, dark: 0x5CC8E8)
            case .rubis: Shade(light: 0xB3286E, dark: 0xC93A80)
            }
        }
        /// Bouton principal survolé
        var fillHover: Shade {
            switch self {
            case .spectre: Shade(light: 0x4331CC, dark: 0x7E6EFF)
            case .glacier: Shade(light: 0x066385, dark: 0x7DD6F0)
            case .rubis: Shade(light: 0x951D59, dark: 0xD9498F)
            }
        }
        /// Texte sur l'aplat
        var onFill: Shade {
            switch self {
            case .spectre: Shade(light: 0xFFFFFF, dark: 0xFFFFFF)
            case .glacier: Shade(light: 0xFFFFFF, dark: 0x05070A)
            case .rubis: Shade(light: 0xFFFFFF, dark: 0xFFFFFF)
            }
        }
        /// Gaine du trait de lumière
        var sheath: Shade {
            switch self {
            case .spectre: Shade(light: 0x5340E6, dark: 0x6D5BFF)
            case .glacier: Shade(light: 0x08779E, dark: 0x1F9CC4)
            case .rubis: Shade(light: 0xB3286E, dark: 0xD9498F)
            }
        }
        /// Trait de lumière d'un front
        var beam: Shade {
            switch self {
            case .spectre: Shade(light: 0x5340E6, dark: 0xF4F1FF)
            case .glacier: Shade(light: 0x08779E, dark: 0xF1FBFF)
            case .rubis: Shade(light: 0xB3286E, dark: 0xFFF1F8)
            }
        }
        /// La teinte donnée au moteur de la plongée (docs/plongee.md) ; nil : pas de plongée, une console est une stèle.
        var dive: (red: Float, green: Float, blue: Float)? {
            switch self {
            case .spectre: (0.5, 0.4, 1)
            case .glacier: (0.13, 0.6, 0.86)
            case .rubis: nil
            }
        }
    }

    /// Couleurs qui ne changent ni avec le thème ni avec la teinte.
    enum Fixed {
        /// Cœur du trait du symbole, tous thèmes et teintes
        static let core: UInt32 = 0xF4F1FF
        /// Les deux moitiés du symbole d'Admin, fond clair
        static let adminPlasterLight: UInt32 = 0x9AA8B1
        /// Les deux moitiés du symbole d'Admin, fond sombre
        static let adminPlasterDark: UInt32 = 0x3A4652
        /// Icône d'app, coin haut gauche du dégradé
        static let tileTop: UInt32 = 0x1A222B
        /// Icône d'app, coin bas droit du dégradé
        static let tileBottom: UInt32 = 0x05070A
        /// Moitié en cristal d'une icône d'app sous 32 px
        static let smallIconFill: UInt32 = 0x9A8CFF
        /// Barre et panneaux en session, sur l'image (flou 26, saturation 1,25) ; opacité 0.88
        static let sessionGlass: UInt32 = 0x090D12
        /// Bord des panneaux en session ; opacité 0.15
        static let sessionLine: UInt32 = 0xE3EDF0
        /// Fond d'un panneau en session pendant qu'un front avance : le flou est coupé ; opacité 0.94
        static let sessionFrontFill: UInt32 = 0x0A0E13
        /// Voile sur la page derrière un dialogue, fond clair ; opacité 0.58
        static let veilLight: UInt32 = 0x05070A
        /// Voile sur la page derrière un dialogue, fond sombre ; opacité 0.64
        static let veilDark: UInt32 = 0x05070A
        /// Ombre d'un menu (descente 14, flou 26), posée sur sa couche : le front découpe le menu ; opacité 0.3
        static let menuShadow: UInt32 = 0x05070A
    }

    /// Un style de texte. `size` : nil quand la taille vient de l'écran.
    struct TextStyle: Sendable {
        let mono: Bool, weight: CGFloat, width: CGFloat, size: CGFloat?
        /// Part de la taille du texte autour, quand `size` manque.
        let relativeSize: CGFloat?
        /// Interlettrage, en part de la taille.
        let tracking: CGFloat
        /// Interligne, en part de la taille.
        let leading: CGFloat?

        /// La police à `size` points, graisse et largeur exactes (axes wght et wdth), chiffres alignés de même largeur.
        /// Les fichiers de brand/v3/fonts doivent être inscrits (`CTFontManagerRegisterFontURLs`).
        func font(_ size: CGFloat? = nil) -> CTFont {
            let axes: [NSNumber: CGFloat] = [0x7767_6874: weight, 0x7764_7468: width]
            let digits = [[kCTFontFeatureTypeIdentifierKey: kNumberSpacingType, kCTFontFeatureSelectorIdentifierKey: kMonospacedNumbersSelector],
                          [kCTFontFeatureTypeIdentifierKey: kNumberCaseType, kCTFontFeatureSelectorIdentifierKey: kUpperCaseNumbersSelector]]
            let d = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: mono ? "Martian Mono" : "Archivo", kCTFontVariationAttribute: axes, kCTFontFeatureSettingsAttribute: digits] as CFDictionary)
            return CTFontCreateWithFontDescriptor(d, size ?? self.size ?? 16, nil)
        }
    }
    enum Text {
        /// Titres h1 à h3 ; la taille vient de l'écran
        static let title = TextStyle(mono: false, weight: 640, width: 125, size: nil, relativeSize: nil, tracking: -0.018, leading: 1.06)
        /// Texte
        static let body = TextStyle(mono: false, weight: 400, width: 100, size: 16, relativeSize: nil, tracking: 0, leading: 1.45)
        /// Gras dans le texte
        static let strong = TextStyle(mono: false, weight: 620, width: 100, size: nil, relativeSize: nil, tracking: 0, leading: nil)
        /// Bouton
        static let button = TextStyle(mono: false, weight: 600, width: 100, size: 15, relativeSize: nil, tracking: 0, leading: nil)
        /// Petit bouton
        static let buttonSmall = TextStyle(mono: false, weight: 600, width: 100, size: 14.5, relativeSize: nil, tracking: 0, leading: nil)
        /// Grand bouton
        static let buttonLarge = TextStyle(mono: false, weight: 600, width: 100, size: 17, relativeSize: nil, tracking: 0, leading: nil)
        /// Bouton sans contour
        static let buttonBare = TextStyle(mono: false, weight: 550, width: 100, size: 15, relativeSize: nil, tracking: 0, leading: nil)
        /// Choix d'un groupe
        static let choice = TextStyle(mono: false, weight: 550, width: 100, size: 14.5, relativeSize: nil, tracking: 0, leading: nil)
        /// Champ de saisie
        static let field = TextStyle(mono: false, weight: 400, width: 100, size: 16, relativeSize: nil, tracking: 0, leading: nil)
        /// Nom d'un champ
        static let fieldLabel = TextStyle(mono: false, weight: 600, width: 100, size: 14, relativeSize: nil, tracking: 0, leading: nil)
        /// Tuiles d'un code
        static let code = TextStyle(mono: true, weight: 500, width: 100, size: 26, relativeSize: nil, tracking: 0, leading: 1)
        /// Codes, adresses, mesures dans une phrase
        static let measure = TextStyle(mono: true, weight: 400, width: 100, size: nil, relativeSize: 0.86, tracking: -0.02, leading: nil)
    }

    enum Radius {
        /// Pastille d'un interrupteur
        static let knob: CGFloat = 4
        /// Bouton, choix actif, tuile de code
        static let control: CGFloat = 6
        /// Interrupteur
        static let toggle: CGFloat = 7
        /// Ligne survolée, avis en session
        static let row: CGFloat = 8
        /// Groupe de choix, jaquette, bouton rond en session
        static let group: CGFloat = 9
        /// Champ, panneau en session
        static let field: CGFloat = 10
        /// Fenêtre, vignette
        static let window: CGFloat = 12
        /// Panneau près de l'horloge, surfaces de la télé
        static let panel: CGFloat = 14
        /// Dalle, carte, feuille
        static let card: CGFloat = 16
        /// Voyant d'état
        static let dot: CGFloat = 2
    }

    /// Côté du coin coupé à 45°, en bas à droite.
    enum Chamfer {
        /// Bouton principal
        static let primaryButton: CGFloat = 9.9
        /// Avis en session, petites surfaces
        static let notice: CGFloat = 12
        /// Pastille flottante
        static let sessionButton: CGFloat = 13
        /// Barre et panneaux en session
        static let session: CGFloat = 16
        /// Question au centre de l'image
        static let sessionCard: CGFloat = 22
        /// Tiroir en session, téléphone et tablette (coin haut gauche)
        static let touchDrawer: CGFloat = 26
        /// Test du profil Auto, grande feuille
        static let sheet: CGFloat = 28
        /// Barre en session, télé
        static let tvSession: CGFloat = 30
        /// Panneau en session, télé
        static let tvPanel: CGFloat = 34
        /// Question au centre, télé
        static let tvCard: CGFloat = 40
    }

    enum Size {
        /// Bouton, hauteur minimale
        static let buttonHeight: CGFloat = 44
        /// Bouton, marge de côté
        static let buttonPadding: CGFloat = 18
        /// Petit bouton, marge de côté (même hauteur)
        static let buttonSmallPadding: CGFloat = 14
        /// Grand bouton
        static let buttonLargeHeight: CGFloat = 54
        /// Grand bouton, marge de côté
        static let buttonLargePadding: CGFloat = 28
        /// Bouton sans contour, marge de côté
        static let buttonBarePadding: CGFloat = 12
        /// Groupe de choix, marge autour des choix
        static let choicePadding: CGFloat = 3
        /// Champ de saisie
        static let fieldHeight: CGFloat = 46
        /// Champ, marge de côté
        static let fieldPadding: CGFloat = 14
        /// Interrupteur
        static let toggleWidth: CGFloat = 46
        /// Interrupteur
        static let toggleHeight: CGFloat = 26
        /// Interrupteur, côté de la pastille
        static let toggleKnob: CGFloat = 18
        /// Interrupteur, course de la pastille
        static let toggleTravel: CGFloat = 20
        /// Contour du focus
        static let focusWidth: CGFloat = 2
        /// Écart du contour du focus
        static let focusGap: CGFloat = 3
        /// Épaisseur d'un picto sur sa grille de 24
        static let iconStroke: CGFloat = 1.6
        /// Côté d'un picto, en part de la taille du texte
        static let iconScale: CGFloat = 1.32
        /// Côté du voyant, en part de la taille du texte
        static let dotScale: CGFloat = 0.62
    }

    enum Mix {
        /// Bouton survolé : part de la couleur du texte
        static let hover: CGFloat = 0.08
        /// Bouton enfoncé : part de la couleur du texte
        static let press: CGFloat = 0.15
        /// Bouton principal enfoncé : part de l'aplat, le reste en noir
        static let fillPress: CGFloat = 0.84
    }

    /// Une courbe de Bézier d'animation.
    struct Curve: Sendable {
        let x1: Double, y1: Double, x2: Double, y2: Double
        /// `ms` : la durée, en millisecondes.
        func animation(_ ms: Double) -> Animation { .timingCurve(x1, y1, x2, y2, duration: ms / 1000) }
        var timing: CAMediaTimingFunction { CAMediaTimingFunction(controlPoints: Float(x1), Float(y1), Float(x2), Float(y2)) }
    }
    enum Curves {
        /// Ce qui arrive : ouvrir, passer, déplier, repère, cascade
        static let out = Curve(x1: 0.2, y1: 0.9, x2: 0.1, y2: 1)
        /// Ce qui part : fermer, replier
        static let sym = Curve(x1: 0.6, y1: 0, x2: 0.2, y2: 1)
        /// Le trait de lumière traverse la coupe du bloc
        static let beam = Curve(x1: 0.3, y1: 0, x2: 0.5, y2: 1)
        /// Les moitiés du bloc s'écartent
        static let split = Curve(x1: 0.5, y1: 0.04, x2: 0.36, y2: 1)
        /// Les moitiés du bloc se rejoignent
        static let join = Curve(x1: 0.35, y1: 0, x2: 0.2, y2: 1)
        /// La lumière qui passe dans la coupe pendant une connexion
        static let wait = Curve(x1: 0.45, y1: 0, x2: 0.55, y2: 1)
    }

    /// Durées en millisecondes, distances en points (docs/mouvement.md).
    enum Motion {
        static let openMin: Double = 250
        static let openPerPoint: Double = 0.11
        static let openMax: Double = 420
        static let openCurve = Curves.out
        static let openStartAlone: Double = 44
        static let openStartMin: Double = 36
        static let openStartShare: Double = 0.55
        static let itemsDuration: Double = 260
        static let itemsDelayShare: Double = 0.42
        static let itemsShift: Double = 7
        static let itemsMaxCount: Double = 40
        static let itemsCurve = Curves.out
        static let closeDuration: Double = 170
        static let closeCurve = Curves.sym
        static let closeEndShare: Double = 0.6
        static let swapDuration: Double = 260
        static let swapCurve = Curves.out
        static let swapLeaveDuration: Double = 90
        static let swapLeaveShift: Double = 18
        static let swapSizeThreshold: Double = 1
        static let swapEnterDelay: Double = 12
        static let swapEnterShift: Double = 10
        static let expandOpen: Double = 260
        static let expandOpenCurve = Curves.out
        static let expandClose: Double = 170
        static let expandCloseCurve = Curves.sym
        static let expandEnterDelay: Double = 40
        static let markerDuration: Double = 240
        static let markerCurve = Curves.out
        static let cascadeDuration: Double = 240
        static let cascadeCurve = Curves.out
        static let cascadeStep: Double = 22
        static let cascadeMaxDelay: Double = 220
        static let cascadeShift: Double = 14
        static let cascadeMaxCount: Double = 24
        static let reducedOpen: Double = 120
        static let reducedClose: Double = 90
        static let frontThickness: Double = 2
        static let frontInset: Double = 1
        static let frontFadeFrom: Double = 0.5
        static let blockBeam: Double = 360
        static let blockOpen: Double = 690
        static let blockClose: Double = 640
        static let blockCloseMinShare: Double = 0.3
        static let blockBeamOff: Double = 360
        static let blockReducedBeam: Double = 0
        static let blockReducedOpen: Double = 220
        static let blockReducedClose: Double = 200
        static let blockWake: Double = 700
        static let blockCrossfade: Double = 420
        static let stepsLoop: Double = 1600
        static let stepsPass: Double = 0.82
        static let stepsCurve = Curves.wait
        static let stepsNext: Double = 240
        static let stepsBeam: Double = 260
        static let stepsFirstBeam: Double = 200
        static let stepsEnd: Double = 120
        static let stepsHold: Double = 180
        static let stepsSlow: Double = 8000
        static let stepsNote: Double = 300
        static let componentHover: Double = 200
        static let componentEnter: Double = 320
    }

    /// La stèle d'une console (docs/plongee.md), en part de sa hauteur ; durées en millisecondes.
    enum Stele {
        static let width: CGFloat = 0.6
        static let half: CGFloat = 0.8
        static let radiusLarge: CGFloat = 0.075
        static let radiusSmall: CGFloat = 0.02
        static let topOffset: CGFloat = -0.02
        static let topScale: CGFloat = 1.07
        static let bottomOffset: CGFloat = -0.015
        static let bottomScale: CGFloat = 1.05
        static let hue: CGFloat = 64
        static let saturate: CGFloat = 1.12
        static let beamRest: CGFloat = 2
        static let beamLit: CGFloat = 4
        static let beamRestColor: UInt32 = 0xFFF1F8
        static let beamLitColor: UInt32 = 0xFFFAFD
        static let beamGlow1: UInt32 = 0xFFF1F8
        static let beamGlow2: UInt32 = 0xFF8FC2
        static let beamGlow3: UInt32 = 0xD9498F
        static let beamOff: UInt32 = 0x05070A
        static let smallImage: CGFloat = 0.84
        static let smallRadiusLarge: CGFloat = 0.09
        static let smallRadiusSmall: CGFloat = 0.03
        static let smallCutTop: CGFloat = 0.2
        static let smallCutBottom: CGFloat = 0.62
        static let smallGap: CGFloat = 0.02
        static let smallOff: CGFloat = 0.5
        static let motionBeam: CGFloat = 300
        static let motionOpen: CGFloat = 720
        static let motionClose: CGFloat = 560
        static let motionBeamOff: CGFloat = 300
        static let motionPower: CGFloat = 1.7
        static let motionTravel: CGFloat = 0.92
        static let motionGrow: CGFloat = 1.7
    }

    /// La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les moitiés de `Mark`, sur la même grille. L'état du moment vient de kybernow_rules::steps.
    enum StepMark {
        static let size: CGFloat = 1.24
        static let margin: CGFloat = 2
        static let outline: CGFloat = 3.4
        static let cut: [CGFloat] = [4.5, 43.5, 43.5, 4.5]
        static let line: CGFloat = 4.5
        static let light: CGFloat = 9.5
        static let glow: [CGFloat] = [2, 6]
        static let lightLength: CGFloat = 20
        static let lightFrom: CGFloat = -26
        static let lightTo: CGFloat = 62
        static let wash: CGFloat = 0.13
        static let lineAlpha: CGFloat = 0.4
        static let reducedLineAlpha: CGFloat = 0.6
        static let todoLight: UInt32 = 0x4D5963
        static let todoDark: UInt32 = 0xA5B3BC
        static let doneLight: UInt32 = 0x2F3B45
        static let doneDark: UInt32 = 0xD3DEE3
    }

    /// Démarrage, en millisecondes depuis la première image de l'app (docs/mouvement.md).
    enum Startup {
        static let normalWake: ClosedRange<Double> = 0...200
        static let normalBeam: ClosedRange<Double> = 90...330
        static let normalMove: ClosedRange<Double> = 200...560
        static let normalPicture: ClosedRange<Double> = 240...600
        static let normalHome: ClosedRange<Double> = 330...640
        static let normalHomeShift: Double = 10
        static let firstMove: ClosedRange<Double> = 60...420
        static let firstHome: ClosedRange<Double> = 200...560
        static let titleWake: ClosedRange<Double> = 0...200
        static let titleText: ClosedRange<Double> = 180...380
        static let titleReducedFade: Double = 200
        static let slowSay: Double = 2000
        static let slowOffer: Double = 8000
    }

    /// Le symbole : grille de 48, vue de 50 (une unité de marge). Tracés : M, L, C et Z en absolu (`KN.path`).
    enum Mark {
        static let view = CGRect(x: -1, y: -1, width: 50, height: 50)
        static let topLeft = "M7 0L42.275 0C42.76 0 43.198 0.293 43.384 0.741C43.569 1.19 43.466 1.706 43.123 2.049L2.049 43.123C1.706 43.466 1.19 43.569 0.741 43.384C0.293 43.198 0 42.76 0 42.275L0 7C0 3.134 3.134 0 7 0Z"
        static let bottomRight = "M48 5.725L48 41C48 44.866 44.866 48 41 48L5.725 48C5.24 48 4.802 47.707 4.616 47.259C4.431 46.81 4.534 46.294 4.877 45.951L45.951 4.877C46.294 4.534 46.81 4.431 47.259 4.616C47.707 4.802 48 5.24 48 5.725Z"
        /// Chaque moitié à peine rentrée, à remplir d'abord de la couleur de sa première facette : le fond ne paraît pas entre deux facettes lissées.
        static let topLeftUnder = "M7.296 0.576L41.16 0.576C41.626 0.576 42.046 0.857 42.224 1.287C42.403 1.718 42.304 2.214 41.974 2.543L2.543 41.974C2.214 42.304 1.718 42.403 1.287 42.224C0.857 42.046 0.576 41.626 0.576 41.16L0.576 7.296C0.576 3.585 3.585 0.576 7.296 0.576Z"
        static let bottomRightUnder = "M47.424 6.84L47.424 40.704C47.424 44.415 44.415 47.424 40.704 47.424L6.84 47.424C6.374 47.424 5.954 47.143 5.776 46.713C5.597 46.282 5.696 45.786 6.026 45.457L45.457 6.026C45.786 5.696 46.282 5.597 46.713 5.776C47.143 5.954 47.424 6.374 47.424 6.84Z"
        static let seam = (from: CGPoint(x: 3.5, y: 44.5), to: CGPoint(x: 44.5, y: 3.5))
        static let sheathWidth: CGFloat = 1.1, coreWidth: CGFloat = 0.45, adminSheathWidth: CGFloat = 2, facetStroke: CGFloat = 0.15
        /// Les facettes du cristal : tracé et couleur, à remplir et à cerner de la même couleur.
        static let topLeftFacets: [Tint: [(String, UInt32)]] = [
            .spectre: [("M15.52 0L12.5 15.07L13.17 15.94L27.47 10.13L36.72 0Z", 0x8171FF), ("M0 7L0 14.03L12.5 15.07L15.52 0L7 0L6.22 0.04L5.44 0.18L4.69 0.39L3.96 0.69L3.28 1.07L2.64 1.53L2.05 2.05L1.53 2.64L1.07 3.28L0.69 3.96L0.39 4.69L0.18 5.44L0.04 6.22Z", 0x9384FF), ("M11.08 24.11L14.74 28.71L17.05 28.12L29.72 15.46L27.47 10.13L13.17 15.94Z", 0x6653F5), ("M0 35.26L0 42.27L0.05 42.62L0.2 42.94L0.44 43.2L0.74 43.38L1.08 43.47L1.43 43.45L1.77 43.33L2.05 43.12L5.81 39.36L14.74 28.71L11.08 24.11L4.53 26.8Z", 0x6551F3), ("M13.17 15.94L12.5 15.07L0 14.03L0 22.15L4.53 26.8L11.08 24.11Z", 0x7F6FFF), ("M42.27 0L36.72 0L27.47 10.13L29.72 15.46L43.12 2.05L43.33 1.77L43.45 1.43L43.47 1.08L43.38 0.74L43.2 0.44L42.94 0.2L42.62 0.05Z", 0x6451F3), ("M0 35.26L4.53 26.8L0 22.15Z", 0x7C6BFF), ("M14.74 28.71L5.81 39.36L17.05 28.12Z", 0x482FCB)],
            .glacier: [("M15.52 0L12.5 15.07L13.17 15.94L27.47 10.13L36.72 0Z", 0x3EADD3), ("M0 7L0 14.03L12.5 15.07L15.52 0L7 0L6.22 0.04L5.44 0.18L4.69 0.39L3.96 0.69L3.28 1.07L2.64 1.53L2.05 2.05L1.53 2.64L1.07 3.28L0.69 3.96L0.39 4.69L0.18 5.44L0.04 6.22Z", 0x5ABCDD), ("M11.08 24.11L14.74 28.71L17.05 28.12L29.72 15.46L27.47 10.13L13.17 15.94Z", 0x1B91BB), ("M0 35.26L0 42.27L0.05 42.62L0.2 42.94L0.44 43.2L0.74 43.38L1.08 43.47L1.43 43.45L1.77 43.33L2.05 43.12L5.81 39.36L14.74 28.71L11.08 24.11L4.53 26.8Z", 0x1B8FB9), ("M13.17 15.94L12.5 15.07L0 14.03L0 22.15L4.53 26.8L11.08 24.11Z", 0x3BABD2), ("M42.27 0L36.72 0L27.47 10.13L29.72 15.46L43.12 2.05L43.33 1.77L43.45 1.43L43.47 1.08L43.38 0.74L43.2 0.44L42.94 0.2L42.62 0.05Z", 0x1B8FB8), ("M0 35.26L4.53 26.8L0 22.15Z", 0x35A8D0), ("M14.74 28.71L5.81 39.36L17.05 28.12Z", 0x0F6484)],
        ]
        static let bottomRightFacets: [Tint: [(String, UInt32)]] = [
            .spectre: [("M16.61 36.88L9.14 48L33.5 48L38.81 39.89L37 35.05L35.24 31.79L29.1 28.66Z", 0x6653F6), ("M48 26.99L48 7.22L35.24 31.79L37 35.05L40.11 37.52Z", 0x6450F2), ("M48 6.35L43.58 7.25L34.12 16.71L29.1 28.66L35.24 31.79L48 7.22Z", 0x7361FF), ("M48 26.99L40.11 37.52L40 40.41L44.91 46.8L45.36 46.47L45.95 45.95L46.47 45.36L46.93 44.72L47.31 44.04L47.61 43.31L47.82 42.56L47.96 41.78L48 41Z", 0x5B46E6), ("M29.1 28.66L34.12 16.71L13.94 36.89L16.61 36.88Z", 0x9F92FF), ("M44.91 46.8L40 40.41L38.81 39.89L33.5 48L41 48L41.78 47.96L42.56 47.82L43.31 47.61L44.04 47.31L44.72 46.93Z", 0x5A44E4), ("M16.61 36.88L13.94 36.89L4.88 45.95L4.67 46.23L4.55 46.57L4.53 46.92L4.62 47.26L4.8 47.56L5.06 47.8L5.38 47.95L5.73 48L9.14 48Z", 0x8878FF), ("M40.11 37.52L37 35.05L38.81 39.89L40 40.41Z", 0x624EEF), ("M46.23 4.67L45.95 4.88L43.58 7.25L48 6.35L48 5.73L47.95 5.38L47.8 5.06L47.56 4.8L47.26 4.62L46.92 4.53L46.57 4.55Z", 0x7664FF)],
            .glacier: [("M16.61 36.88L9.14 48L33.5 48L38.81 39.89L37 35.05L35.24 31.79L29.1 28.66Z", 0x1B92BC), ("M48 26.99L48 7.22L35.24 31.79L37 35.05L40.11 37.52Z", 0x1A8EB7), ("M48 6.35L43.58 7.25L34.12 16.71L29.1 28.66L35.24 31.79L48 7.22Z", 0x27A1CB), ("M48 26.99L40.11 37.52L40 40.41L44.91 46.8L45.36 46.47L45.95 45.95L46.47 45.36L46.93 44.72L47.31 44.04L47.61 43.31L47.82 42.56L47.96 41.78L48 41Z", 0x1781A7), ("M29.1 28.66L34.12 16.71L13.94 36.89L16.61 36.88Z", 0x6EC6E4), ("M44.91 46.8L40 40.41L38.81 39.89L33.5 48L41 48L41.78 47.96L42.56 47.82L43.31 47.61L44.04 47.31L44.72 46.93Z", 0x167FA5), ("M16.61 36.88L13.94 36.89L4.88 45.95L4.67 46.23L4.55 46.57L4.53 46.92L4.62 47.26L4.8 47.56L5.06 47.8L5.38 47.95L5.73 48L9.14 48Z", 0x49B3D7), ("M40.11 37.52L37 35.05L38.81 39.89L40 40.41Z", 0x1A8BB3), ("M46.23 4.67L45.95 4.88L43.58 7.25L48 6.35L48 5.73L47.95 5.38L47.8 5.06L47.56 4.8L47.26 4.62L46.92 4.53L46.57 4.55Z", 0x2BA3CD)],
        ]
    }

    /// Les pictos : grille de 24, trait de 1.6, bouts droits, angles vifs.
    enum Icon: String, CaseIterable, Sendable {
        case displays
        case ecran
        case sound
        case power
        case apps
        case guests
        case lend
        case recordings
        case update
        case home
        case access
        case network
        case security
        case help
        case devices
        case accounts
        case teams
        case sso
        case version
        case tv
        case tablet
        case phone
        case laptop
        case pad
        case plus
        case code
        case reglages
        case ok
        case non
        case suite
        case bas
        case retour
        case fleche
        case biais
        case lire
        case scan
        case route
        case horloge
        case telecharger
        case corbeille
        case stylet
        case micro
        case texte
        case cadenas
        case menu
        case pi
        case navigateur
        case disque
        case carnet
        case etoile
        case oeil
        case oeilnon
        case clavier
        case curseur
        case loupe
        case image
        case info
        case nuage
        case ecranplus
        case clavier2
        case souris2
        case sticks
        case vibre
        case oeil2
        case passkey
        case lettre
        case chercher
        case alerte
        case lien
        case stop
        case rec
        case partage
        case stats
        case menuClavier
        case fin
        case grille
        case plein
        case muet
        case microno
        case cam
        case camno
        case commandes
        case sessionPartage
        case sessionClavier
        case sessionFin
        case max
        case auto
        case globe
        case sessionStats
        case aide
        case vite
        case rond
        case haut
        case sessionTv
        case sessionTablet
        case sessionPhone
        case effacer
        case envoi
        var data: String {
            switch self {
            case .displays: "M3 4.5L21 4.5L21 16L3 16ZM9 20L15 20M12 16L12 20M14.5 7.5L9.5 13"
            case .ecran: "M3 4.5L21 4.5L21 16L3 16ZM9 20L15 20M12 16L12 20"
            case .sound: "M4 9.5L7.5 9.5L12 5.5L12 18.5L7.5 14.5L4 14.5ZM15.5 9C16.361 9.759 16.854 10.852 16.854 12C16.854 13.148 16.361 14.241 15.5 15M18 6.5C19.531 7.919 20.401 9.912 20.401 12C20.401 14.088 19.531 16.081 18 17.5"
            case .power: "M19.5 14C18.664 17.896 15.089 20.583 11.115 20.302C7.14 20.022 3.978 16.86 3.698 12.885C3.417 8.911 6.104 5.336 10 4.5C7.377 7.123 7.377 11.377 10 14C12.623 16.623 16.877 16.623 19.5 14Z"
            case .apps: "M4 4L11 4L11 11L4 11ZM13.5 4L20 4L20 11L13.5 11ZM4 13.5L11 13.5L11 20L4 20ZM20 13.5L13.5 20"
            case .guests: "M9 11.5C10.767 11.5 12.2 10.067 12.2 8.3C12.2 6.533 10.767 5.1 9 5.1C7.233 5.1 5.8 6.533 5.8 8.3C5.8 10.067 7.233 11.5 9 11.5ZM3.5 19.5L3.5 18C3.5 15.791 5.291 14 7.5 14L10.5 14C12.709 14 14.5 15.791 14.5 18L14.5 19.5M15.5 5.4C16.688 5.899 17.46 7.062 17.46 8.35C17.46 9.638 16.688 10.801 15.5 11.3M17.5 14.3C19.276 14.758 20.512 16.366 20.5 18.2L20.5 19.5"
            case .lend: "M8 15.8C10.154 15.8 11.9 14.054 11.9 11.9C11.9 9.746 10.154 8 8 8C5.846 8 4.1 9.746 4.1 11.9C4.1 14.054 5.846 15.8 8 15.8ZM11.9 12L21 12L21 16M17 12L17 15"
            case .recordings: "M3 6.5L15.5 6.5L15.5 17.5L3 17.5ZM15.5 10.5L21 7.5L21 16.5L15.5 13.5"
            case .update: "M19.5 12C19.502 15.565 16.995 18.639 13.502 19.353C10.009 20.067 6.497 18.223 5.1 14.944C3.703 11.664 4.808 7.854 7.742 5.83C10.677 3.807 14.631 4.128 17.2 6.6M19.5 3.5L19.5 7.5L15.5 7.5"
            case .home: "M3.5 11L16 4.5L20.5 8L20.5 20L3.5 20ZM9 20L9 14L14 14L14 20"
            case .access: "M8 15.8C10.154 15.8 11.9 14.054 11.9 11.9C11.9 9.746 10.154 8 8 8C5.846 8 4.1 9.746 4.1 11.9C4.1 14.054 5.846 15.8 8 15.8ZM11.9 12L21 12L21 16M17 12L17 15"
            case .network: "M4 4L10 4L10 9L4 9ZM14 15L20 15L20 20L14 20ZM4 15L10 15L10 20L4 20ZM7 9L7 15M10 17.5L14 17.5"
            case .security: "M12 3.5L19.5 6.3L19.5 11.5C19.5 15.8 16.5 18.8 12 20.5C7.5 18.8 4.5 15.8 4.5 11.5L4.5 6.3ZM15.5 8.5L8.5 15.5"
            case .help: "M14.5 4.2C12.809 4 11.138 4.711 10.11 6.068C9.082 7.426 8.85 9.226 9.5 10.8L3.8 16.5L7.5 20.2L13.2 14.5C14.774 15.15 16.574 14.918 17.932 13.89C19.289 12.862 20 11.191 19.8 9.5L16.8 12.5L13.8 11.8L13.1 8.8Z"
            case .devices: "M3 5L16 5L16 14L3 14ZM6.5 18L12 18M18 9L21.5 9L21.5 19L18 19Z"
            case .accounts: "M12 11.5C14.043 11.5 15.7 9.843 15.7 7.8C15.7 5.757 14.043 4.1 12 4.1C9.957 4.1 8.3 5.757 8.3 7.8C8.3 9.843 9.957 11.5 12 11.5ZM5 20L5 18.5C5 16.291 6.791 14.5 9 14.5L15 14.5C17.209 14.5 19 16.291 19 18.5L19 20"
            case .teams: "M4 20L4 9.5L12 4L20 9.5L20 20ZM9 20L9 16L15 16L15 20M9 11.5L10 11.5M14 11.5L15 11.5"
            case .sso: "M4 12L15 12M11.5 8.5L15 12L11.5 15.5M13 4L20 4L20 20L13 20"
            case .version: "M4 8.5L12 4L20 8.5L20 15.5L12 20L4 15.5ZM4 8.5L12 13L20 8.5M12 13L12 20"
            case .tv: "M2.5 5L21.5 5L21.5 16.5L2.5 16.5ZM7 20L9 16.5M17 20L15 16.5"
            case .tablet: "M4 5L20 5L20 19L4 19ZM18 11.5L18 12.5"
            case .phone: "M7.5 3L16.5 3L16.5 21L7.5 21ZM11 18.5L13 18.5"
            case .laptop: "M5 5.5L19 5.5L19 15.5L5 15.5ZM2.5 19L21.5 19L19 15.5L5 15.5Z"
            case .pad: "M7.5 7L16.5 7C17.931 7.114 19.243 7.836 20.104 8.984C20.965 10.132 21.292 11.595 21 13L20 17C19.798 17.727 19.205 18.278 18.465 18.426C17.726 18.574 16.966 18.293 16.5 17.7L14.5 15L9.5 15L7.5 17.7C7.034 18.293 6.274 18.574 5.535 18.426C4.795 18.278 4.202 17.727 4 17L3 13C2.708 11.595 3.035 10.132 3.896 8.984C4.757 7.836 6.069 7.114 7.5 7ZM8.5 9.5L8.5 12.5M7 11L10 11M15.5 11L16 11"
            case .plus: "M12 5L12 19M5 12L19 12"
            case .code: "M4 6L8.5 6L8.5 11L4 11ZM15.5 6L20 6L20 11L15.5 11ZM4 13.5L8.5 13.5L8.5 18.5L4 18.5ZM9.7 6L14.2 6L14.2 11L9.7 11ZM9.7 13.5L14.2 13.5L14.2 18.5L9.7 18.5ZM15.5 13.5L20 13.5L20 18.5L15.5 18.5Z"
            case .reglages: "M4 7.5L13 7.5M17 7.5L20 7.5M15 5.5L15 9.5M4 16.5L7 16.5M11 16.5L20 16.5M9 14.5L9 18.5"
            case .ok: "M5 12.5L9.5 17L19 7"
            case .non: "M6 6L18 18M18 6L6 18"
            case .suite: "M9.5 5.5L16 12L9.5 18.5"
            case .bas: "M5.5 9.5L12 16L18.5 9.5"
            case .retour: "M14.5 5.5L8 12L14.5 18.5"
            case .fleche: "M5 12L18.5 12M12.5 6L18.5 12L12.5 18"
            case .biais: "M6 18L18 6M9 6L18 6L18 15"
            case .lire: "M8 5.5L8 18.5L18.5 12Z"
            case .scan: "M4 8.5L4 4L8.5 4M15.5 4L20 4L20 8.5M20 15.5L20 20L15.5 20M8.5 20L4 20L4 15.5M7.5 12L16.5 12"
            case .route: "M3 18.5C8 18.5 7 12.5 12 12.5C17 12.5 16 6.5 21 6.5M3 21L21 21"
            case .horloge: "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM12 7.5L12 12L15 14.5"
            case .telecharger: "M12 4L12 15M7 10.5L12 15.5L17 10.5M4.5 20L19.5 20"
            case .corbeille: "M4.5 7L19.5 7M9 7L9 4.5L15 4.5L15 7M6.5 7L7.5 20L16.5 20L17.5 7"
            case .stylet: "M4.5 19.5L5.7 14.8L16 4.5L19.5 8L9.2 18.3ZM13.5 7L17 10.5"
            case .micro: "M9.5 4L14.5 4L14.5 13L9.5 13ZM6 11L6 12C6 15.314 8.686 18 12 18C15.314 18 18 15.314 18 12L18 11M12 18L12 21"
            case .texte: "M4.5 6.5L4.5 5L16.5 5L16.5 6.5M10.5 5L10.5 18M8.5 18L12.5 18M15 12.5L15 11L21 11L21 12.5M18 11L18 18M16.7 18L19.3 18"
            case .cadenas: "M6 11L18 11L18 20L6 20ZM8.5 11L8.5 8C8.5 6.067 10.067 4.5 12 4.5C13.933 4.5 15.5 6.067 15.5 8L15.5 11"
            case .menu: "M4 7.5L20 7.5M4 16.5L20 16.5"
            case .pi: "M4 7L20 7L20 17L4 17ZM8 10L12 10L12 14L8 14ZM15.5 10L17 10M15.5 13.5L17 13.5M7 7L7 5M10 7L10 5M13 7L13 5"
            case .navigateur: "M3 5L21 5L21 19L3 19ZM3 9L21 9M6 7L6.5 7M8.5 7L9 7"
            case .disque: "M4 6L20 6L20 18L4 18ZM7.5 14.5L11.5 14.5M16 14.5L16.5 14.5"
            case .carnet: "M6 4L19 4L19 20L6 20ZM9.5 8.5L15.5 8.5M9.5 12L15.5 12"
            case .etoile: "M12 3.5L14.6 9L20.6 9.8L16.2 14L17.3 20L12 17.1L6.7 20L7.8 14L3.4 9.8L9.4 9Z"
            case .oeil: "M2.5 12C5 7.5 8.3 5.5 12 5.5C15.7 5.5 19 7.5 21.5 12C19 16.5 15.7 18.5 12 18.5C8.3 18.5 5 16.5 2.5 12ZM12 14.8C13.546 14.8 14.8 13.546 14.8 12C14.8 10.454 13.546 9.2 12 9.2C10.454 9.2 9.2 10.454 9.2 12C9.2 13.546 10.454 14.8 12 14.8Z"
            case .oeilnon: "M2.5 12C5 7.8 8.3 6 12 6C15.7 6 19 7.8 21.5 12C19 16.2 15.7 18 12 18C8.3 18 5 16.2 2.5 12ZM5 19L19 5"
            case .clavier: "M2.5 6.5L21.5 6.5L21.5 17.5L2.5 17.5ZM6 10L7.5 10M10 10L11.5 10M14 10L15.5 10M17.5 10L18 10M7.5 14L16.5 14"
            case .curseur: "M6 3.5L18.5 13.5L12 13.5L8.5 19.5Z"
            case .loupe: "M10.5 17C14.09 17 17 14.09 17 10.5C17 6.91 14.09 4 10.5 4C6.91 4 4 6.91 4 10.5C4 14.09 6.91 17 10.5 17ZM15.3 15.3L20.5 20.5"
            case .image: "M3 5L21 5L21 19L3 19ZM3 19L14.5 7.5M14.5 5L14.5 8"
            case .info: "M12 20.5C16.694 20.5 20.5 16.694 20.5 12C20.5 7.306 16.694 3.5 12 3.5C7.306 3.5 3.5 7.306 3.5 12C3.5 16.694 7.306 20.5 12 20.5ZM12 11L12 16.5M12 7.3L12 9"
            case .nuage: "M7 18.5L17.5 18.5C19.337 18.388 20.812 16.944 20.963 15.11C21.113 13.276 19.894 11.61 18.1 11.2C17.754 8.384 15.483 6.195 12.656 5.953C9.829 5.712 7.219 7.483 6.4 10.2C4.347 10.635 2.93 12.519 3.082 14.612C3.233 16.705 4.906 18.365 7 18.5Z"
            case .ecranplus: "M3 5.5L14 5.5L14 14.5L3 14.5ZM5.5 18.5L11.5 18.5M8.5 14.5L8.5 18.5M17 5.5L21 5.5L21 18.5L17 18.5M17 9L21 5.5"
            case .clavier2: "M2.5 6L21.5 6L21.5 18L2.5 18ZM6 9.5L7 9.5M9.7 9.5L10.7 9.5M13.3 9.5L14.3 9.5M17 9.5L18 9.5M6 12.5L7 12.5M17 12.5L18 12.5M9 15L15 15"
            case .souris2: "M12 3.5C9.239 3.5 7 5.739 7 8.5L7 15.5C7 18.261 9.239 20.5 12 20.5C14.761 20.5 17 18.261 17 15.5L17 8.5C17 5.739 14.761 3.5 12 3.5ZM12 7L12 10.5"
            case .sticks: "M12 3.5C7.306 3.5 3.5 7.306 3.5 12C3.5 16.694 7.306 20.5 12 20.5C16.694 20.5 20.5 16.694 20.5 12C20.5 7.306 16.694 3.5 12 3.5ZM14.5 7.5C12.843 7.5 11.5 8.843 11.5 10.5C11.5 12.157 12.843 13.5 14.5 13.5C16.157 13.5 17.5 12.157 17.5 10.5C17.5 8.843 16.157 7.5 14.5 7.5Z"
            case .vibre: "M8 6L16 6L16 18L8 18ZM5 9L5 15M2.5 10.5L2.5 13.5M19 9L19 15M21.5 10.5L21.5 13.5"
            case .oeil2: "M2.5 12C7.5 5 16.5 5 21.5 12C16.5 19 7.5 19 2.5 12ZM12 14.5C13.381 14.5 14.5 13.381 14.5 12C14.5 10.619 13.381 9.5 12 9.5C10.619 9.5 9.5 10.619 9.5 12C9.5 13.381 10.619 14.5 12 14.5Z"
            case .passkey: "M8.5 11C10.433 11 12 9.433 12 7.5C12 5.567 10.433 4 8.5 4C6.567 4 5 5.567 5 7.5C5 9.433 6.567 11 8.5 11ZM3 19.5L3 18.5C3 16.291 4.791 14.5 7 14.5L10 14.5M17 13C18.657 13 20 11.657 20 10C20 8.343 18.657 7 17 7C15.343 7 14 8.343 14 10C14 11.657 15.343 13 17 13ZM17 13L17 20.5M17 16.5L19.5 16.5M17 20L19.5 20"
            case .lettre: "M3 5.5L21 5.5L21 18.5L3 18.5ZM3.5 6L12 13L20.5 6"
            case .chercher: "M10.5 17C14.09 17 17 14.09 17 10.5C17 6.91 14.09 4 10.5 4C6.91 4 4 6.91 4 10.5C4 14.09 6.91 17 10.5 17ZM15.5 15.5L20.5 20.5"
            case .alerte: "M12 4L21 20L3 20ZM12 10L12 15M12 17L12 17.8"
            case .lien: "M10 14C10.752 14.763 11.779 15.193 12.85 15.193C13.921 15.193 14.948 14.763 15.7 14L18.7 11C20.274 9.426 20.274 6.874 18.7 5.3C17.126 3.726 14.574 3.726 13 5.3L12 6.3M14 10C13.248 9.237 12.221 8.807 11.15 8.807C10.079 8.807 9.052 9.237 8.3 10L5.3 13C3.726 14.574 3.726 17.126 5.3 18.7C6.874 20.274 9.426 20.274 11 18.7L12 17.7"
            case .stop: "M6.5 6.5L17.5 6.5L17.5 17.5L6.5 17.5Z"
            case .rec: "M12 18.5C15.59 18.5 18.5 15.59 18.5 12C18.5 8.41 15.59 5.5 12 5.5C8.41 5.5 5.5 8.41 5.5 12C5.5 15.59 8.41 18.5 12 18.5Z"
            case .partage: "M14.5 6.5L8.5 10.5M8.5 13.5L14.5 17.5M17 8C18.381 8 19.5 6.881 19.5 5.5C19.5 4.119 18.381 3 17 3C15.619 3 14.5 4.119 14.5 5.5C14.5 6.881 15.619 8 17 8ZM6 14.5C7.381 14.5 8.5 13.381 8.5 12C8.5 10.619 7.381 9.5 6 9.5C4.619 9.5 3.5 10.619 3.5 12C3.5 13.381 4.619 14.5 6 14.5ZM17 21C18.381 21 19.5 19.881 19.5 18.5C19.5 17.119 18.381 16 17 16C15.619 16 14.5 17.119 14.5 18.5C14.5 19.881 15.619 21 17 21Z"
            case .stats: "M4 20L4 12M9.5 20L9.5 5M15 20L15 11M20 20L20 8"
            case .menuClavier: "M3 6.5L21 6.5L21 17.5L3 17.5ZM6.5 10L7.5 10M10 10L11 10M13.5 10L14.5 10M17 10L17.5 10M7.5 14L16.5 14"
            case .fin: "M12 4L12 12M7.5 6.5C5.246 8.392 4.416 11.491 5.422 14.256C6.429 17.022 9.057 18.862 12 18.862C14.943 18.862 17.571 17.022 18.578 14.256C19.584 11.491 18.754 8.392 16.5 6.5"
            case .grille: "M4 4L10.5 4L10.5 10.5L4 10.5ZM13.5 4L20 4L20 10.5L13.5 10.5ZM4 13.5L10.5 13.5L10.5 20L4 20ZM13.5 13.5L20 13.5L20 20L13.5 20Z"
            case .plein: "M4 9L4 4L9 4M15 4L20 4L20 9M20 15L20 20L15 20M9 20L4 20L4 15"
            case .muet: "M4 9.5L7.5 9.5L12 5.5L12 18.5L7.5 14.5L4 14.5ZM16 9.5L21 14.5M21 9.5L16 14.5"
            case .microno: "M9.5 4L14.5 4L14.5 13L9.5 13ZM6 11L6 12C6 15.314 8.686 18 12 18C15.314 18 18 15.314 18 12L18 11M12 18L12 21M4.5 20L19.5 4"
            case .cam: "M3 7L15 7L15 17L3 17ZM15 10.5L21 7.5L21 16.5L15 13.5"
            case .camno: "M3 7L15 7L15 17L3 17ZM15 10.5L21 7.5L21 16.5L15 13.5M4.5 20.5L18.5 3.5"
            case .commandes: "M6 3.5L18.5 12L13 13L10 18.5Z"
            case .sessionPartage: "M6 14.5C7.381 14.5 8.5 13.381 8.5 12C8.5 10.619 7.381 9.5 6 9.5C4.619 9.5 3.5 10.619 3.5 12C3.5 13.381 4.619 14.5 6 14.5ZM17.5 8.5C18.881 8.5 20 7.381 20 6C20 4.619 18.881 3.5 17.5 3.5C16.119 3.5 15 4.619 15 6C15 7.381 16.119 8.5 17.5 8.5ZM17.5 20.5C18.881 20.5 20 19.381 20 18C20 16.619 18.881 15.5 17.5 15.5C16.119 15.5 15 16.619 15 18C15 19.381 16.119 20.5 17.5 20.5ZM8.2 10.9L15.3 7.2M8.2 13.1L15.3 16.8"
            case .sessionClavier: "M2.5 6L21.5 6L21.5 18L2.5 18ZM6 9.5L7 9.5M9.7 9.5L10.7 9.5M13.3 9.5L14.3 9.5M17 9.5L18 9.5M6 12.5L7 12.5M9.7 12.5L10.7 12.5M13.3 12.5L14.3 12.5M17 12.5L18 12.5M8 15.5L16 15.5"
            case .sessionFin: "M12 3.5L12 11.5M7 6.5C4.682 8.573 3.884 11.861 4.994 14.766C6.103 17.671 8.89 19.59 12 19.59C15.11 19.59 17.897 17.671 19.006 14.766C20.116 11.861 19.318 8.573 17 6.5"
            case .max: "M13 3L5.5 13.5L12 13.5L11 21L18.5 10.5L12 10.5Z"
            case .auto: "M4 20L15 9M17.5 3L17.5 8M15 5.5L20 5.5M19 12L19 15M17.5 13.5L20.5 13.5M9 3.5L9 6.5M7.5 5L10.5 5"
            case .globe: "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM4 12L20 12M12 4C17 9 17 15 12 20M12 4C7 9 7 15 12 20"
            case .sessionStats: "M3 12L7 12L9.5 6L13.5 18L16 12L21 12"
            case .aide: "M12 20C16.418 20 20 16.418 20 12C20 7.582 16.418 4 12 4C7.582 4 4 7.582 4 12C4 16.418 7.582 20 12 20ZM9.8 9.8C9.814 8.666 10.653 7.712 11.775 7.552C12.898 7.392 13.969 8.074 14.3 9.159C14.63 10.243 14.121 11.407 13.1 11.9C12.3 12.3 12 12.9 12 13.7M12 16L12 16.8"
            case .vite: "M4 12L16 12M11 6.5L16.5 12L11 17.5M20 5L20 19"
            case .rond: "M12 17.5C15.038 17.5 17.5 15.038 17.5 12C17.5 8.962 15.038 6.5 12 6.5C8.962 6.5 6.5 8.962 6.5 12C6.5 15.038 8.962 17.5 12 17.5Z"
            case .haut: "M5.5 14.5L12 8L18.5 14.5"
            case .sessionTv: "M3 5L21 5L21 16.5L3 16.5ZM8.5 20L15.5 20"
            case .sessionTablet: "M5 3.5L19 3.5L19 20.5L5 20.5ZM10.5 17.5L13.5 17.5"
            case .sessionPhone: "M7.5 3L16.5 3L16.5 21L7.5 21ZM11 18L13 18"
            case .effacer: "M9 6L21 6L21 18L9 18L3 12ZM12.5 9.5L17.5 14.5M17.5 9.5L12.5 14.5"
            case .envoi: "M4 12L17 12M12 6.5L17.5 12L12 17.5"
            }
        }
        var path: Path { KN.path(data) }
    }

    /// Les signes des boutons de manette : grille de 24, trait de 2.2.
    enum ButtonSign {
        static let strokeWidth: CGFloat = 2.2
        static let croix = "M6.5 6.5L17.5 17.5M17.5 6.5L6.5 17.5"
        static let rond = "M12 18.5C15.59 18.5 18.5 15.59 18.5 12C18.5 8.41 15.59 5.5 12 5.5C8.41 5.5 5.5 8.41 5.5 12C5.5 15.59 8.41 18.5 12 18.5Z"
        static let carre = "M6.5 6.5L17.5 6.5L17.5 17.5L6.5 17.5Z"
        static let triangle = "M12 5.5L19 17.5L5 17.5Z"
        static let lignes = "M5 7.5L19 7.5M5 12L19 12M5 16.5L19 16.5"
        static let cadres = "M4.5 4.5L14.5 4.5L14.5 14.5L4.5 14.5ZM9.5 17.5L9.5 19.5L19.5 19.5L19.5 9.5L17.5 9.5"
        static let veille = "M12 4L12 11.5M7.5 6.7C5.246 8.592 4.416 11.691 5.422 14.456C6.429 17.222 9.057 19.062 12 19.062C14.943 19.062 17.571 17.222 18.578 14.456C19.584 11.691 18.754 8.592 16.5 6.7"
        /// Ce que montre chaque appareil : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire.
        static let legend: [String: [String: String]] = [
            "deck": ["A": "A", "B": "B", "X": "X", "Y": "Y", "L1": "L1", "R1": "R1", "start": "@lignes", "select": "@cadres", "guide": "…"],
            "xbox": ["A": "A", "B": "B", "X": "X", "Y": "Y", "L1": "LB", "R1": "RB", "start": "@lignes", "select": "@cadres", "guide": "@veille"],
            "ps": ["A": "@croix", "B": "@rond", "X": "@carre", "Y": "@triangle", "L1": "L1", "R1": "R1", "start": "@lignes", "select": "Create", "guide": "PS"],
            "switch": ["A": "A", "B": "B", "X": "X", "Y": "Y", "L1": "L", "R1": "R", "start": "+", "select": "−", "guide": "@veille"],
            "tele": ["A": "OK", "B": "@retour", "start": "@lignes"],
            "clavier": ["A": "↵", "B": "x.echap", "X": "X", "Y": "Y", "L1": "[", "R1": "]", "start": "M", "select": "C", "guide": "V"],
        ]
    }

    /// Un tracé en M, L, C, Q et Z absolus, comme ceux de ce fichier.
    static func path(_ data: String) -> Path {
        var p = Path(), command: Character = "M", numbers: [CGFloat] = []
        func flush() {
            func pt(_ i: Int) -> CGPoint { CGPoint(x: numbers[i], y: numbers[i + 1]) }
            switch command {
            case "M": if numbers.count >= 2 { p.move(to: pt(0)) }
            case "L": if numbers.count >= 2 { p.addLine(to: pt(0)) }
            case "Q": if numbers.count >= 4 { p.addQuadCurve(to: pt(2), control: pt(0)) }
            case "C": if numbers.count >= 6 { p.addCurve(to: pt(4), control1: pt(0), control2: pt(2)) }
            default: p.closeSubpath()
            }
            numbers.removeAll(keepingCapacity: true)
        }
        var token = "", started = false
        func number() { if let v = Double(token) { numbers.append(CGFloat(v)) }; token = "" }
        for c in data {
            if c.isLetter { number(); if started { flush() }; command = c; started = true } else if c == " " { number() } else { token.append(c) }
        }
        number()
        if started { flush() }
        return p
    }
}
