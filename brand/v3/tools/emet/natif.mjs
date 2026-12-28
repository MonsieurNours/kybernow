// Jetons, courbes, durées, symbole et pictos en Swift, Kotlin et Rust.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { chemin, ETATS, ETATS_EN, TAILLES } from "../icones-systeme.mjs";
import { AVIS, CRISTAL, J, S, T, TEINTES, TOUTES_TEINTES, V3, VECTEURS, aPlat, dessous, entrees, hexa, maj1, majuscules, reel, trace } from "../source.mjs";

const teinteCles = Object.keys(J.tints.spectre).filter((k) => J.tints.spectre[k].css);
const argb = (c, a = 1) => "0x" + Math.round(a * 255).toString(16).toUpperCase().padStart(2, "0") + c.slice(1).toUpperCase();
const doc = (v) => (v.role ? v.role : "");
const picto = Object.entries(T.pictos.traces).map(([k, d]) => [k, trace(d, 1, 0, 0, 3)]);
const bouton = Object.entries(T.boutons.traces).map(([k, d]) => [k, trace(d)]);
const demarrage = () => aPlat(J.startup).filter(({ nom }) => !nom.startsWith("images"));
const marque = () => entrees(J.stepMark);
/** Le mouvement à plat : [nom, valeur ou courbe]. */
const PREFIXE = { open: "open", close: "close", swap: "swap", expand: "expand", marker: "marker", cascade: "cascade", reduced: "reduced", front: "front", block: "block", steps: "steps", component: "component" };
const mouvement = () => entrees(J.motion).flatMap(([g, o]) => Object.entries(o).flatMap(([k, v]) => {
  if (k === "items") return Object.entries(v).map(([a, b]) => ["items" + maj1(a), b]);
  if (k === "glow") return [];
  return [[PREFIXE[g] + maj1(k), v]];
}));
const ENTIERS = new Set(["itemsMaxCount", "cascadeMaxCount"]);

// ── Swift ───────────────────────────────────────────────────────────────────

function swift() {
  const O = (n, l, d = "") => `${d ? `    /// ${d}\n` : ""}    enum ${n} {\n${l.join("\n")}\n    }`;
  const teinte = (v) => `Shade(light: ${hexa(v.light)}, dark: ${hexa(v.dark)})`;
  const cg = (g) => entrees(J[g]).map(([k, v]) => `        /// ${doc(v)}\n        static let ${k}: CGFloat = ${v.value}`);
  const facettes = (m) => TEINTES.map((t) => `            .${t}: [${S.facettes[m][t].map(([d, c]) => `(${JSON.stringify(trace(d))}, ${hexa(c)})`).join(", ")}],`).join("\n");
  return `// ${AVIS}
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
    /// Une couleur et ses deux thèmes. \`color\` suit l'apparence de la vue ; \`fixed\` impose la sienne (session, télé).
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

${O("Colors", entrees(J.colors).map(([k, v]) => `        /// ${doc(v)}\n        static let ${k} = ${teinte(v)}`), "Couleurs communes aux deux teintes.")}

    /// La teinte du cristal, choisie pour chaque ordinateur.
    enum Tint: String, CaseIterable, Codable, Sendable {
        case ${TOUTES_TEINTES.join(", ")}
        /// Celles que l'on propose pour un ordinateur ; les autres sont réservées aux consoles.
        static let choices: [Tint] = [${TEINTES.map((t) => "." + t).join(", ")}]
${teinteCles.map((k) => `        /// ${doc(J.tints.spectre[k])}\n        var ${k}: Shade {\n            switch self {\n${TOUTES_TEINTES.map((t) => `            case .${t}: ${teinte(J.tints[t][k])}`).join("\n")}\n            }\n        }`).join("\n")}
        /// La teinte donnée au moteur de la plongée (docs/plongee.md) ; nil : pas de plongée, une console est une stèle.
        var dive: (red: Float, green: Float, blue: Float)? {
            switch self {
${TEINTES.map((t) => `            case .${t}: (${J.tints[t].dive.join(", ")})`).join("\n")}
${TOUTES_TEINTES.filter((t) => !TEINTES.includes(t)).map((t) => `            case .${t}: nil`).join("\n")}
            }
        }
    }

${O("Fixed", entrees(J.fixed).map(([k, v]) => `        /// ${doc(v)}${v.alpha ? ` ; opacité ${v.alpha}` : ""}\n        static let ${k}: UInt32 = ${hexa(v.value)}`), "Couleurs qui ne changent ni avec le thème ni avec la teinte.")}

    /// Un style de texte. \`size\` : nil quand la taille vient de l'écran.
    struct TextStyle: Sendable {
        let mono: Bool, weight: CGFloat, width: CGFloat, size: CGFloat?
        /// Part de la taille du texte autour, quand \`size\` manque.
        let relativeSize: CGFloat?
        /// Interlettrage, en part de la taille.
        let tracking: CGFloat
        /// Interligne, en part de la taille.
        let leading: CGFloat?

        /// La police à \`size\` points, graisse et largeur exactes (axes wght et wdth), chiffres alignés de même largeur.
        /// Les fichiers de brand/v3/fonts doivent être inscrits (\`CTFontManagerRegisterFontURLs\`).
        func font(_ size: CGFloat? = nil) -> CTFont {
            let axes: [NSNumber: CGFloat] = [0x7767_6874: weight, 0x7764_7468: width]
            let digits = [[kCTFontFeatureTypeIdentifierKey: kNumberSpacingType, kCTFontFeatureSelectorIdentifierKey: kMonospacedNumbersSelector],
                          [kCTFontFeatureTypeIdentifierKey: kNumberCaseType, kCTFontFeatureSelectorIdentifierKey: kUpperCaseNumbersSelector]]
            let d = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: mono ? "${J.fonts.mono.family}" : "${J.fonts.text.family}", kCTFontVariationAttribute: axes, kCTFontFeatureSettingsAttribute: digits] as CFDictionary)
            return CTFontCreateWithFontDescriptor(d, size ?? self.size ?? 16, nil)
        }
    }
${O("Text", entrees(J.styles).map(([k, s]) => `        /// ${doc(s)}\n        static let ${k} = TextStyle(mono: ${s.font === "mono"}, weight: ${s.weight}, width: ${s.width}, size: ${s.size ?? "nil"}, relativeSize: ${s.relativeSize ?? "nil"}, tracking: ${s.tracking}, leading: ${s.leading ?? "nil"})`))}

${O("Radius", cg("radii"))}

${O("Chamfer", cg("chamfers"), "Côté du coin coupé à 45°, en bas à droite.")}

${O("Size", cg("components"))}

${O("Mix", cg("mixes"))}

    /// Une courbe de Bézier d'animation.
    struct Curve: Sendable {
        let x1: Double, y1: Double, x2: Double, y2: Double
        /// \`ms\` : la durée, en millisecondes.
        func animation(_ ms: Double) -> Animation { .timingCurve(x1, y1, x2, y2, duration: ms / 1000) }
        var timing: CAMediaTimingFunction { CAMediaTimingFunction(controlPoints: Float(x1), Float(y1), Float(x2), Float(y2)) }
    }
${O("Curves", entrees(J.curves).map(([k, v]) => `        /// ${doc(v)}\n        static let ${k} = Curve(${["x1", "y1", "x2", "y2"].map((n, i) => `${n}: ${v.value[i]}`).join(", ")})`))}

${O("Motion", mouvement().map(([k, v]) => (typeof v === "string" ? `        static let ${k} = Curves.${v}` : `        static let ${k}: Double = ${v}`)), "Durées en millisecondes, distances en points (docs/mouvement.md).")}

${O("Stele", aPlat(J.stele).map(({ nom, valeur }) => (typeof valeur === "string" ? `        static let ${nom}: UInt32 = ${hexa(valeur)}` : `        static let ${nom}: CGFloat = ${valeur}`)), "La stèle d'une console (docs/plongee.md), en part de sa hauteur ; durées en millisecondes.")}

    /// La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les moitiés de \`Mark\`, sur la même grille. L'état du moment vient de kybernow_rules::steps.
    enum StepMark {
${marque().map(([k, v]) => `        static let ${k}${Array.isArray(v) ? `: [CGFloat] = [${v.join(", ")}]` : typeof v === "string" ? `: UInt32 = ${hexa(v)}` : `: CGFloat = ${v}`}`).join("\n")}
    }

${O("Startup", demarrage().map(({ nom, valeur }) => (Array.isArray(valeur) ? `        static let ${nom}: ClosedRange<Double> = ${valeur.join("...")}` : `        static let ${nom}: Double = ${valeur}`)), "Démarrage, en millisecondes depuis la première image de l'app (docs/mouvement.md).")}

    /// Le symbole : grille de ${S.grille}, vue de ${S.vue[2]} (une unité de marge). Tracés : M, L, C et Z en absolu (\`KN.path\`).
    enum Mark {
        static let view = CGRect(x: ${S.vue.slice(0, 2).join(", y: ")}, width: ${S.vue[2]}, height: ${S.vue[3]})
        static let topLeft = ${JSON.stringify(trace(S.hautGauche))}
        static let bottomRight = ${JSON.stringify(trace(S.basDroite))}
        /// Chaque moitié à peine rentrée, à remplir d'abord de la couleur de sa première facette : le fond ne paraît pas entre deux facettes lissées.
        static let topLeftUnder = ${JSON.stringify(dessous("hautGauche"))}
        static let bottomRightUnder = ${JSON.stringify(dessous("basDroite"))}
        static let seam = (from: CGPoint(x: ${S.coupe[0]}, y: ${S.coupe[1]}), to: CGPoint(x: ${S.coupe[2]}, y: ${S.coupe[3]}))
        static let sheathWidth: CGFloat = ${S.gaine}, coreWidth: CGFloat = ${S.coeur}, adminSheathWidth: CGFloat = ${J.logo.adminSheath}, facetStroke: CGFloat = ${S.facetteBord}
        /// Les facettes du cristal : tracé et couleur, à remplir et à cerner de la même couleur.
        static let topLeftFacets: [Tint: [(String, UInt32)]] = [
${facettes("hautGauche")}
        ]
        static let bottomRightFacets: [Tint: [(String, UInt32)]] = [
${facettes("basDroite")}
        ]
    }

    /// Les pictos : grille de ${T.pictos.grille}, trait de ${T.pictos.trait}, bouts droits, angles vifs.
    enum Icon: String, CaseIterable, Sendable {
${picto.map(([k]) => `        case ${k}`).join("\n")}
        var data: String {
            switch self {
${picto.map(([k, d]) => `            case .${k}: ${JSON.stringify(d)}`).join("\n")}
            }
        }
        var path: Path { KN.path(data) }
    }

    /// Les signes des boutons de manette : grille de 24, trait de ${T.boutons.trait}.
    enum ButtonSign {
        static let strokeWidth: CGFloat = ${T.boutons.trait}
${bouton.map(([k, d]) => `        static let ${k} = ${JSON.stringify(d)}`).join("\n")}
        /// Ce que montre chaque appareil : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire.
        static let legend: [String: [String: String]] = [
${Object.entries(T.boutons.legende).map(([a, l]) => `            "${a}": [${Object.entries(l).map(([k, v]) => `"${k}": ${JSON.stringify(v)}`).join(", ")}],`).join("\n")}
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
`;
}

// ── Kotlin ──────────────────────────────────────────────────────────────────

function kotlin() {
  const kd = (v) => reel(v), dp = (g) => entrees(J[g]).map(([k, v]) => `        /** ${doc(v)} */\n        val ${k} = ${v.value}.dp`).join("\n");
  const cles = [...entrees(J.colors).map(([k]) => k), ...teinteCles];
  const palette = (t, th) => `Palette(${[...entrees(J.colors).map(([, v]) => v[th]), ...teinteCles.map((k) => J.tints[t][k][th])].map((c) => `Color(${argb(c)})`).join(", ")})`;
  return `// ${AVIS}
//
// Jetons de KyberNow 0.90 pour l'app Android et Android TV. Le calcul des gestes
// est dans le cœur (kybernow_rules::motion, docs/mouvement.md).

package fr.leslignesclaires.kybernow.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object KnTokens {
    enum class Tint { ${TOUTES_TEINTES.map(maj1).join(", ")} }
    /** Celles que l'on propose pour un ordinateur ; les autres sont réservées aux consoles. */
    val tintChoices = listOf(${TEINTES.map((t) => "Tint." + maj1(t)).join(", ")})

    /** Toutes les couleurs d'un thème et d'une teinte. */
    data class Palette(
${cles.map((k) => `        /** ${doc(J.colors[k] ?? J.tints.spectre[k])} */\n        val ${k}: Color,`).join("\n")}
    )
${TOUTES_TEINTES.flatMap((t) => [["light", "Light"], ["dark", "Dark"]].map(([th, n]) => `    private val ${t}${n} = ${palette(t, th)}`)).join("\n")}

    fun palette(dark: Boolean, tint: Tint = Tint.Spectre): Palette = when (tint) {
${TOUTES_TEINTES.map((t) => `        Tint.${maj1(t)} -> if (dark) ${t}Dark else ${t}Light`).join("\n")}
    }

    /** Couleurs qui ne changent ni avec le thème ni avec la teinte. */
    object Fixed {
${entrees(J.fixed).map(([k, v]) => `        /** ${doc(v)} */\n        val ${k} = Color(${argb(v.value, v.alpha)})`).join("\n")}
    }

    /** Un style : graisse (wght), largeur (wdth), taille en sp (null : celle de l'écran), interlettrage et interligne en part de la taille. */
    data class Style(val mono: Boolean, val weight: Int, val width: Float, val size: Float?, val relativeSize: Float?, val tracking: Float, val leading: Float?)
    object Text {
${entrees(J.styles).map(([k, s]) => `        /** ${doc(s)} */\n        val ${k} = Style(${s.font === "mono"}, ${s.weight}, ${s.width}f, ${s.size ? s.size + "f" : "null"}, ${s.relativeSize ? s.relativeSize + "f" : "null"}, ${s.tracking}f, ${s.leading ? s.leading + "f" : "null"})`).join("\n")}
    }

    object Radius {
${dp("radii")}
    }

    /** Côté du coin coupé à 45°, en bas à droite. */
    object Chamfer {
${dp("chamfers")}
    }

    object Size {
${entrees(J.components).map(([k, v]) => `        /** ${doc(v)} */\n        ${/Scale$|Stroke$/.test(k) ? `const val ${k} = ${v.value}f` : `val ${k} = ${v.value}.dp`}`).join("\n")}
    }

    object Curves {
${entrees(J.curves).map(([k, v]) => `        /** ${doc(v)} */\n        val ${k} = CubicBezierEasing(${v.value.map((x) => x + "f").join(", ")})`).join("\n")}
    }

    /** Durées en millisecondes, distances en dp (docs/mouvement.md). */
    object Motion {
${mouvement().map(([k, v]) => (typeof v === "string" ? `        val ${k} = Curves.${v}` : `        const val ${k} = ${ENTIERS.has(k) ? v : kd(v)}`)).join("\n")}
    }

    /** La stèle d'une console (docs/plongee.md), en part de sa hauteur ; durées en millisecondes. */
    object Stele {
${aPlat(J.stele).map(({ nom, valeur }) => (typeof valeur === "string" ? `        val ${nom} = Color(${argb(valeur)})` : `        const val ${nom} = ${valeur}f`)).join("\n")}
    }

    /** La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les moitiés du symbole et leur coupe, sur une grille de 48. L'état du moment vient de kybernow_rules::steps. */
    object StepMark {
        const val plaster = ${JSON.stringify(trace(S.hautGauche))}
        const val crystal = ${JSON.stringify(trace(S.basDroite))}
${marque().map(([k, v]) => (Array.isArray(v) ? `        val ${k} = floatArrayOf(${v.map((x) => x + "f").join(", ")})` : typeof v === "string" ? `        val ${k} = Color(${argb(v)})` : `        const val ${k} = ${v}f`)).join("\n")}
    }

    /** Démarrage, en millisecondes depuis la première image de l'app (docs/mouvement.md). */
    object Startup {
${demarrage().map(({ nom, valeur }) => (Array.isArray(valeur) ? `        val ${nom} = ${valeur.join("..")}` : `        const val ${nom} = ${valeur}`)).join("\n")}
    }

    /** Les signes des boutons de manette : grille de 24, trait de ${T.boutons.trait}. */
    object ButtonSign {
        const val strokeWidth = ${T.boutons.trait}f
${bouton.map(([k, d]) => `        const val ${k} = ${JSON.stringify(d)}`).join("\n")}
        /** Ce que montre chaque appareil : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire. */
        val legend: Map<String, Map<String, String>> = mapOf(
${Object.entries(T.boutons.legende).map(([a, l]) => `            "${a}" to mapOf(${Object.entries(l).map(([k, v]) => `"${k}" to ${JSON.stringify(v)}`).join(", ")}),`).join("\n")}
        )
    }

    /** Les pictos : grille de ${T.pictos.grille}, trait de ${T.pictos.trait}, bouts droits (\`PathParser().parsePathString(…)\`). */
    object Icons {
${picto.map(([k, d]) => `        const val ${k} = ${JSON.stringify(d)}`).join("\n")}
    }
}
`;
}

// ── Rust ────────────────────────────────────────────────────────────────────

function rust() {
  const cles = [...entrees(J.colors).map(([k]) => k), ...teinteCles], snake = (k) => majuscules(k).toLowerCase();
  const palette = (t, th) => `Palette { ${[...entrees(J.colors).map(([k, v]) => [k, v[th]]), ...teinteCles.map((k) => [k, J.tints[t][k][th]])].map(([k, c]) => `${snake(k)}: ${hexa(c)}`).join(", ")} }`;
  const f32 = (g, p) => entrees(J[g]).map(([k, v]) => `/// ${doc(v)}\npub const ${p}_${majuscules(k)}: f32 = ${reel(v.value)};`).join("\n");
  const fac = (m) => TEINTES.map((t) => `pub const ${m === "hautGauche" ? "TOP_LEFT" : "BOTTOM_RIGHT"}_${t.toUpperCase()}: &[(&str, u32)] = &[${S.facettes[m][t].map(([d, c]) => `(${JSON.stringify(trace(d))}, ${hexa(c)})`).join(", ")}];`).join("\n");
  const cristal = (p, m) => CRISTAL[p].includes(m);
  return `// ${AVIS}
//
// Jetons de KyberNow 0.90 pour les apps en Rust (Linux, Raspberry Pi, téléviseurs
// LG, icônes près de l'horloge). Sans dépendance : à inclure par \`#[path]\` ou
// \`include!\`. Couleurs : 0xRRVVBB. Tracés : M, L, C, Q et Z en absolu
// (\`segments\`). Le mouvement est dans kybernow_rules::motion.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tint { #[default] ${TOUTES_TEINTES.map(maj1).join(", ")} }
/// Celles que l'on propose pour un ordinateur ; les autres sont réservées aux consoles.
pub const TINT_CHOICES: [Tint; ${TEINTES.length}] = [${TEINTES.map((t) => "Tint::" + maj1(t)).join(", ")}];

/// Toutes les couleurs d'un thème et d'une teinte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
${cles.map((k) => `    /// ${doc(J.colors[k] ?? J.tints.spectre[k])}\n    pub ${snake(k)}: u32,`).join("\n")}
}

${TOUTES_TEINTES.flatMap((t) => ["light", "dark"].map((th) => `pub const ${t.toUpperCase()}_${th.toUpperCase()}: Palette = ${palette(t, th)};`)).join("\n")}

pub const fn palette(dark: bool, tint: Tint) -> Palette {
    match (tint, dark) {
${TOUTES_TEINTES.map((t) => `        (Tint::${maj1(t)}, false) => ${t.toUpperCase()}_LIGHT,\n        (Tint::${maj1(t)}, true) => ${t.toUpperCase()}_DARK,`).join("\n")}
    }
}

/// La teinte donnée au moteur de la plongée (docs/plongee.md) ; \`None\` : pas de plongée, une console est une stèle.
pub const fn dive(tint: Tint) -> Option<[f32; 3]> {
    match tint {
${TEINTES.map((t) => `        Tint::${maj1(t)} => Some([${J.tints[t].dive.map(reel).join(", ")}]),`).join("\n")}
${TOUTES_TEINTES.filter((t) => !TEINTES.includes(t)).map((t) => `        Tint::${maj1(t)} => None,`).join("\n")}
    }
}

${entrees(J.fixed).map(([k, v]) => `/// ${doc(v)}\npub const ${majuscules(k)}: u32 = ${hexa(v.value)};${v.alpha ? `\npub const ${majuscules(k)}_ALPHA: f32 = ${reel(v.alpha)};` : ""}`).join("\n")}

/// Un style : graisse (wght), largeur (wdth), taille en points (\`None\` : celle
/// de l'écran), interlettrage et interligne en part de la taille.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle { pub mono: bool, pub weight: u16, pub width: f32, pub size: Option<f32>, pub relative_size: Option<f32>, pub tracking: f32, pub leading: Option<f32> }
${entrees(J.styles).map(([k, s]) => `/// ${doc(s)}\npub const TEXT_${majuscules(k)}: TextStyle = TextStyle { mono: ${s.font === "mono"}, weight: ${s.weight}, width: ${reel(s.width)}, size: ${s.size ? `Some(${reel(s.size)})` : "None"}, relative_size: ${s.relativeSize ? `Some(${reel(s.relativeSize)})` : "None"}, tracking: ${reel(s.tracking)}, leading: ${s.leading ? `Some(${reel(s.leading)})` : "None"} };`).join("\n")}

${f32("radii", "RADIUS")}

${f32("chamfers", "CHAMFER")}

${f32("components", "SIZE")}

${f32("mixes", "MIX")}

/// Le symbole, sur une grille de ${S.grille} (une unité de marge autour).
pub const MARK_TOP_LEFT: &str = ${JSON.stringify(trace(S.hautGauche))};
pub const MARK_BOTTOM_RIGHT: &str = ${JSON.stringify(trace(S.basDroite))};
/// Chaque moitié à peine rentrée, à remplir d'abord de la couleur de sa première facette : le fond ne paraît pas entre deux facettes lissées.
pub const MARK_TOP_LEFT_UNDER: &str = ${JSON.stringify(dessous("hautGauche"))};
pub const MARK_BOTTOM_RIGHT_UNDER: &str = ${JSON.stringify(dessous("basDroite"))};
pub const MARK_SEAM: [f32; 4] = [${S.coupe.map(reel).join(", ")}];
pub const MARK_SHEATH_WIDTH: f32 = ${reel(S.gaine)};
pub const MARK_CORE_WIDTH: f32 = ${reel(S.coeur)};
pub const MARK_ADMIN_SHEATH_WIDTH: f32 = ${reel(J.logo.adminSheath)};
pub const MARK_FACET_STROKE: f32 = ${reel(S.facetteBord)};
${fac("hautGauche")}
${fac("basDroite")}

/// Quelles moitiés sont en cristal : (haut gauche, bas droite).
${Object.keys(CRISTAL).map((p) => `pub const CRYSTAL_${p.toUpperCase()}: (bool, bool) = (${cristal(p, "hautGauche")}, ${cristal(p, "basDroite")});`).join("\n")}

/// Les pictos : grille de ${T.pictos.grille}, trait de ${T.pictos.trait}, bouts droits, angles vifs.
${picto.map(([k, d]) => `pub const ICON_${majuscules(k)}: &str = ${JSON.stringify(d)};`).join("\n")}

/// La stèle d'une console (docs/plongee.md), en part de sa hauteur ; durées en millisecondes.
${aPlat(J.stele).map(({ nom, valeur }) => (typeof valeur === "string" ? `pub const STELE_${majuscules(nom)}: u32 = ${hexa(valeur)};` : `pub const STELE_${majuscules(nom)}: f32 = ${reel(valeur)};`)).join("\n")}

/// La marque d'une étape de connexion (docs/plongee.md, « Les étapes ») : les moitiés MARK_TOP_LEFT et MARK_BOTTOM_RIGHT, sur la même grille. L'état du moment vient de kybernow_rules::steps.
${marque().map(([k, v]) => (Array.isArray(v) ? `pub const STEP_MARK_${majuscules(k)}: [f32; ${v.length}] = [${v.map(reel).join(", ")}];` : typeof v === "string" ? `pub const STEP_MARK_${majuscules(k)}: u32 = ${hexa(v)};` : `pub const STEP_MARK_${majuscules(k)}: f32 = ${reel(v)};`)).join("\n")}

/// Démarrage, en millisecondes depuis la première image de l'app (docs/mouvement.md).
${demarrage().map(({ nom, valeur }) => (Array.isArray(valeur) ? `pub const STARTUP_${majuscules(nom)}: (f32, f32) = (${valeur.map(reel).join(", ")});` : `pub const STARTUP_${majuscules(nom)}: f32 = ${reel(valeur)};`)).join("\n")}

/// Les signes des boutons de manette : grille de 24, trait de ${T.boutons.trait}.
pub const BUTTON_SIGN_STROKE: f32 = ${reel(T.boutons.trait)};
${bouton.map(([k, d]) => `pub const BUTTON_SIGN_${majuscules(k)}: &str = ${JSON.stringify(d)};`).join("\n")}
/// Ce que montre chaque appareil pour chaque bouton : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire.
pub const BUTTON_LEGEND: &[(&str, &[(&str, &str)])] = &[
${Object.entries(T.boutons.legende).map(([a, l]) => `    ("${a}", &[${Object.entries(l).map(([k, v]) => `("${k}", ${JSON.stringify(v)})`).join(", ")}]),`).join("\n")}
];

/// Un morceau de tracé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment { Move(f32, f32), Line(f32, f32), Quad(f32, f32, f32, f32), Cubic(f32, f32, f32, f32, f32, f32), Close }

/// Les morceaux d'un tracé de ce fichier.
pub fn segments(data: &str) -> impl Iterator<Item = Segment> + '_ {
    let mut rest = data;
    std::iter::from_fn(move || {
        let command = rest.chars().next()?;
        let body = &rest[1..];
        let end = body.find(|c: char| c.is_ascii_uppercase()).unwrap_or(body.len());
        let mut n = body[..end].split(' ').filter_map(|v| v.parse::<f32>().ok());
        rest = &body[end..];
        let mut v = || n.next().unwrap_or(0.0);
        Some(match command {
            'M' => Segment::Move(v(), v()),
            'L' => Segment::Line(v(), v()),
            'Q' => Segment::Quad(v(), v(), v(), v()),
            'C' => Segment::Cubic(v(), v(), v(), v(), v(), v()),
            _ => Segment::Close,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traces_lisibles() {
        let s: Vec<Segment> = segments("M1 2L-3.5 4Q1 1 2 2C0 0 1 1 2 2Z").collect();
        assert_eq!(s, [Segment::Move(1.0, 2.0), Segment::Line(-3.5, 4.0), Segment::Quad(1.0, 1.0, 2.0, 2.0), Segment::Cubic(0.0, 0.0, 1.0, 1.0, 2.0, 2.0), Segment::Close]);
        for d in [MARK_TOP_LEFT, MARK_BOTTOM_RIGHT, ICON_PAD, ICON_CADENAS] {
            assert!(matches!(segments(d).next(), Some(Segment::Move(..))), "{d}");
        }
    }
}
`;
}

function rustIcones() {
  const P = ["station", "link"];
  return `// ${AVIS}
//
// Les icônes près de l'horloge pour le code Rust (Windows, Linux) : le masque de
// chaque taille (PNG blanc et transparent, à teinter en noir ou en blanc selon la
// barre) et son tracé (règle pair-impair). À placer à côté du dossier \`masques/\`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Product { Station, Link }

/// L'état montré. S'ils se cumulent, l'ordre de priorité est : attention,
/// enregistrement, prêté, session, mise à jour, repos ([\`State::pick\`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State { ${ETATS.map((e) => maj1(ETATS_EN[e])).join(", ")} }

impl State {
    pub const ALL: [State; ${ETATS.length}] = [${ETATS.map((e) => "State::" + maj1(ETATS_EN[e])).join(", ")}];

    /// Le seul état à montrer parmi ceux qui sont vrais.
    pub fn pick(active: &[State]) -> State {
        [State::Stopped, State::Attention, State::Recording, State::Lent, State::Session, State::Update].into_iter().find(|s| active.contains(s)).unwrap_or(State::Idle)
    }
}

/// Les tailles tracées au pixel.
pub const SIZES: [u32; ${TAILLES.length}] = [${TAILLES.join(", ")}];

/// La taille tracée dont \`px\` est un multiple exact (40 = 2 × 20, 48 = 2 × 24, 64 = 2 × 32) : à agrandir
/// sans lissage. Sinon la plus grande qui tient, à centrer : jamais d'étirement, qui rendrait le trait flou.
pub fn drawn_size(px: u32) -> u32 {
    SIZES.into_iter().rev().find(|s| px % s == 0).or_else(|| SIZES.into_iter().rev().find(|s| *s <= px)).unwrap_or(SIZES[0])
}

/// Le masque PNG d'une taille tracée (\`SIZES\`).
pub fn mask(product: Product, state: State, size: u32) -> Option<&'static [u8]> {
    Some(match (product, state, size) {
${P.flatMap((p) => ETATS.flatMap((e) => TAILLES.map((n) => `        (Product::${maj1(p)}, State::${maj1(ETATS_EN[e])}, ${n}) => include_bytes!("masques/${p}-${ETATS_EN[e]}-${n}.png"),`))).join("\n")}
        _ => return None,
    })
}

/// Le tracé d'une taille tracée, sur sa grille.
pub fn path(product: Product, state: State, size: u32) -> Option<&'static str> {
    Some(match (product, state, size) {
${P.flatMap((p) => ETATS.flatMap((e) => TAILLES.map((n) => `        (Product::${maj1(p)}, State::${maj1(ETATS_EN[e])}, ${n}) => ${JSON.stringify(trace(chemin(n, p, e)))},`))).join("\n")}
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tout_est_la() {
        for product in [Product::Station, Product::Link] {
            for state in State::ALL {
                for size in SIZES {
                    assert!(mask(product, state, size).is_some_and(|m| m.starts_with(b"\\x89PNG")));
                    assert!(path(product, state, size).is_some_and(|p| p.starts_with('M')));
                }
            }
        }
        assert_eq!([16, 28, 40, 48, 64].map(drawn_size), [16, 24, 20, 24, 32]);
        assert_eq!(State::pick(&[State::Session, State::Recording]), State::Recording);
        assert_eq!(State::pick(&[]), State::Idle);
    }
}
`;
}

// ── Mouvement du cœur (apps/core/rules/src/motion) ──────────────────────────

function valeursCoeur() {
  const renomme = { itemsMaxCount: "ITEMS_MAX", cascadeMaxCount: "CASCADE_MAX", swapLeaveDuration: "SWAP_LEAVE_DURATION" };
  const courbe = (n) => `Curve { ${["x1", "y1", "x2", "y2"].map((k, i) => `${k}: ${reel(J.curves[n].value[i])}`).join(", ")} }`;
  const L = [`// ${AVIS}`, "//", "// Durées (ms), distances (points) et courbes du mouvement (`motion` et `curves` de jetons.json).", "", "use super::Curve;", ""];
  for (const [k, v] of entrees(J.curves)) L.push(`/// ${doc(v)}.`, `pub const CURVE_${majuscules(k)}: Curve = ${courbe(k)};`);
  L.push("");
  for (const [k, v] of mouvement()) {
    const n = renomme[k] ?? majuscules(k);
    L.push(typeof v === "string" ? `pub const ${n}: Curve = CURVE_${majuscules(v)};` : ENTIERS.has(k) ? `pub const ${n}: usize = ${v};` : `pub const ${n}: f64 = ${reel(v)};`);
  }
  return L.join("\n") + "\n";
}

// ── Le bloc et la plongée (apps/core/rules/src/block, brand/v3/source/plongee) ──

/** Le fond du thème, de 0 à 1. */
const clarte = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);

function valeursBloc() {
  const m = J.stele.motion, d = J.startup, a = (l) => `[${l.map((x) => reel(+x.toFixed(6))).join(", ")}]`, paire = ([x, y]) => `(${reel(x)}, ${reel(y)})`;
  const L = [`// ${AVIS}`, "//", "// Couleurs, durées de la stèle et temps du démarrage (`tints`, `stele` et `startup` de jetons.json).", "",
    "/// La teinte dans le cristal : Spectre, Glacier, Rubis (jamais vivante).", `pub const DIVE: [[f64; 3]; 3] = [${["spectre", "glacier", "rubis"].map((t) => a(J.tints[t].dive ?? [0, 0, 0])).join(", ")}];`,
    `pub const GROUND_LIGHT: [f64; 3] = ${a(clarte(J.colors.background.light))};`, `pub const GROUND_DARK: [f64; 3] = ${a(clarte(J.colors.background.dark))};`, "",
    ...["beam", "open", "close", "beamOff"].map((k) => `pub const STELE_${majuscules(k)}: f64 = ${reel(m[k])};`), "",
    "// Début et fin, en millisecondes depuis la première image de l'app.",
    ...Object.entries({ normal: ["wake", "beam", "move", "picture", "home"], first: ["move", "home"], title: ["wake"] }).flatMap(([g, l]) => l.map((k) => `pub const STARTUP_${majuscules(g)}_${majuscules(k)}: (f64, f64) = ${paire(d[g][k])};`)),
    `pub const STARTUP_NORMAL_HOME_SHIFT: f64 = ${reel(d.normal.homeShift)};`];
  return L.join("\n") + "\n";
}

/** Ce que le calcul des étapes prend à la marque (apps/core/rules/src/steps). */
function valeursEtapes() {
  const m = J.stepMark, [x1, y1, x2, y2] = m.cut;
  return [`// ${AVIS}`, "//", "// La marque d'une étape (`stepMark` de jetons.json), en unités de sa grille ; ses durées sont dans motion::values.", "",
    `pub const CUT_LENGTH: f64 = ${reel(+Math.hypot(x2 - x1, y2 - y1).toFixed(6))};`,
    ...["lightLength", "lightFrom", "lightTo", "wash", "lineAlpha", "reducedLineAlpha"].map((k) => `pub const ${majuscules(k)}: f64 = ${reel(m[k])};`)].join("\n") + "\n";
}

/** Les programmes de dessin, assemblés pour chaque langage depuis la même source. */
export function programmes() {
  const lis = (f) => readFileSync(join(V3, "source/plongee", f), "utf8"), commun = lis("commun.glsl"), corps = { bloc: lis("bloc.glsl"), images: lis("images.glsl") };
  const glsl = (v, n) => { const [une, ...reste] = lis(`prelude-es${v}.glsl`).split("\n"); return `${une}\n// ${AVIS}\n${reste.join("\n")}${commun}${corps[n]}${lis(`fin-es${v}.glsl`)}`; };
  const metal = `// ${AVIS}\n` + lis("prelude.metal") + Object.entries({ vivant: "bloc", images: "images" }).map(([nom, n]) => lis("programme.metal").replace("CORPS_", () => commun + corps[n]).replaceAll("NOM_", nom)).join("") + lis("voile.metal");
  return { bloc: glsl(300, "bloc"), images: glsl(300, "images"), imagesEs2: glsl(100, "images"), metal };
}

function vecteursCoeur() {
  const V = VECTEURS, a = (l) => `[${l.map(reel).join(", ")}]`, cmd = (c) => (c ? `Some(${a(c)})` : "None");
  const front = (v, fade) => `    FrontVector { size: ${a(v.taille)}, chamfer: ${reel(v.coin)}, command: ${cmd(v.commande)}, from_end: ${v.bas}, duration: ${reel(v.duree)},\n        samples: &[${v.instants.map((i) => a([i.ms, i.d, i[fade]])).join(", ")}],\n        clip_at: ${reel(v.coupe?.d ?? 0)}, clip: &[${(v.coupe?.points ?? []).map(a).join(", ")}],\n        items: &[${(v.elements ?? []).map((e) => `(${a(e.rect)}, ${a([e.retard, e.duree, ...e.decalage])})`).join(", ")}] },`;
  return `// ${AVIS}
//
// Relevés de la maquette dans Chrome (brand/v3/tools/releve-mouvement.mjs).

pub struct FrontVector {
    pub size: [f64; 2],
    pub chamfer: f64,
    /// La commande : x, y, largeur, hauteur, dans la surface.
    pub command: Option<[f64; 4]>,
    pub from_end: bool,
    pub duration: f64,
    /// Temps, distance du front, opacité (du trait à l'ouverture, de la surface à la fermeture).
    pub samples: &'static [[f64; 3]],
    pub clip_at: f64,
    pub clip: &'static [[f64; 2]],
    /// Rectangle d'un élément ; retard, durée, décalage x et y.
    pub items: &'static [([f64; 4], [f64; 4])],
}

pub struct ResumeVector {
    pub size: [f64; 2],
    pub chamfer: f64,
    pub command: Option<[f64; 4]>,
    pub opened_at: f64,
    pub closing: [f64; 2],
    pub closed_at: f64,
    pub reopening: [f64; 2],
    pub duration: f64,
}

pub struct SwapVector {
    pub forward: bool,
    /// Durée et décalage du départ.
    pub leave: [f64; 2],
    /// Durée, taille avant, taille après.
    pub size: [f64; 3],
    pub enter: &'static [[f64; 3]],
}

pub struct ExpandVector {
    pub open: bool,
    pub duration: f64,
    pub travel: [f64; 2],
    pub opacity: [f64; 2],
    pub samples: &'static [[f64; 2]],
}

pub struct MarkerVector {
    pub from: [f64; 4],
    pub to: [f64; 4],
    /// Temps, x, largeur.
    pub samples: &'static [[f64; 3]],
}

pub const OPEN: &[FrontVector] = &[
${V.ouvre.map((v) => front(v, "trait")).join("\n")}
];

pub const CLOSE: &[FrontVector] = &[
${V.ferme.map((v) => front(v, "opacite")).join("\n")}
];

pub const RESUME: &[ResumeVector] = &[
${V.reprise.map((v) => `    ResumeVector { size: ${a(v.taille)}, chamfer: ${reel(v.coin)}, command: ${cmd(v.commande)}, opened_at: ${reel(v.ouvertA)}, closing: ${a(v.ferme)}, closed_at: ${reel(v.fermeA)}, reopening: ${a(v.rouvre)}, duration: ${reel(v.duree)} },`).join("\n")}
];

/// Retard, durée, décalage ; \`None\` : l'élément n'est pas animé.
pub const CASCADE: &[Option<[f64; 3]>] = &[
${V.cascade.map((c) => (c ? `    Some(${a([c.retard, c.duree, c.decalage[0]])}),` : "    None,")).join("\n")}
];

pub const SWAP: &[SwapVector] = &[
${V.passe.map((p) => `    SwapVector { forward: ${p.sens === 1}, leave: ${a([p.depart.duree, p.depart.decalage[0]])}, size: ${a([p.taille.duree, p.taille.de, p.taille.a])}, enter: &[${p.entrees.map((e) => a([e.retard, e.duree, e.decalage[0]])).join(", ")}] },`).join("\n")}
];

pub const EXPAND: &[ExpandVector] = &[
${V.deplie.map((d) => `    ExpandVector { open: ${d.ouvert}, duration: ${reel(d.duree)}, travel: ${a([d.de, d.a])}, opacity: ${a(d.opacite)}, samples: &[${d.instants.filter((i) => d.ouvert || i.ms < d.duree).map((i) => a([i.ms, i.hauteur])).join(", ")}] },`).join("\n")}
];

pub const MARKER: MarkerVector = MarkerVector { from: ${a(V.repere.de)}, to: ${a(V.repere.a)}, samples: &[${V.repere.instants.map((i) => a([i.ms, i.x, i.l])).join(", ")}] };
`;
}

export const natif = () => ({
  "swift/KyberNowTokens.swift": swift(), "kotlin/KnTokens.kt": kotlin(), "rust/tokens.rs": rust(), "icones-systeme/rust/tray_icons.rs": rustIcones(),
  "programmes/bloc.es300.frag": programmes().bloc, "programmes/images.es300.frag": programmes().images, "programmes/images.es100.frag": programmes().imagesEs2, "programmes/Bloc.metal": programmes().metal,
  "swift/BlockProgram.swift": `// ${AVIS}\n\n/// Le programme du bloc et de la plongée (docs/plongee.md), compilé par Metal au premier lancement, puis gardé par le système.\npublic enum BlockProgram {\n    public static let source = #\"\"\"\n${programmes().metal}\"\"\"#\n}\n`,
  "rust/block/values.rs": valeursBloc(), "rust/steps/values.rs": valeursEtapes(),
  "rust/motion/values.rs": valeursCoeur(), "rust/motion/vectors.rs": vecteursCoeur(),
});
