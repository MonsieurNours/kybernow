// kybernow-display : écrans virtuels de KyberNow Station pour Mac
// (docs/station-macos.md, jalon 3), pilotés par Admin (`display/mac.rs`).
//
// Une requête JSON par ligne sur l'entrée standard, une réponse JSON par ligne
// sur la sortie : {"ok": true, ...} ou {"ok": false, "error": "..."}.
//
//   create     {"slot", "width", "height", "refresh", "hidpi"}  → {"id"}
//   remove     {"slot"}
//   isolate    {"screens": [{"id", "x", "y", "width", "height", "refresh", "hidpi"}], "keep_others"}
//              → {"screens": [{"id", "width", "height", "refresh", "x", "y"} | null], "to_switch_off"}
//   switch_off → {"state": "wait" | "more" | "done"} ou {"kept_on"} : éteint un écran du Mac au plus
//              (`kept_on` : pourquoi ils restent allumés, extinction.swift)
//   light      rallume les écrans du Mac jusqu'à la fin de la session (aucune image reçue)
//   restore    rend les écrans du Mac ; sans écran virtuel restant, l'agent s'arrête
//   state      {"ids"} → {"modes": [{"width", "height", "refresh"}], "displays", "others"}
//   set_mode   {"id", "width", "height", "refresh", "hidpi"} → {"width", "height", "refresh"}
//   displays   → {"displays": [{"id", "x", "y", "width", "height", "refresh", "primary"}]}
//   set_hdr    {"id", "on"} → {"supported", "before", "active"} (mode du même écran, en HDR ou en SDR)
//   hdr        {"id"} → {"supported", "active"}
//   extend     {"width", "height", "refresh", "hidpi", "left", "name", "serial"}
//              → {"id", "width", "height", "refresh", "x", "y"} : l'écran en plus (extra.swift)
//   retract    → {"windows": fenêtres remises à leur place}
//   ping
//
// Le son de la session passe par les commandes ponctuelles `audio …`
// (audio.swift), l'app du début de la session par `apps`, `launch`, `close`
// et `locked` (apps.swift).
//
// Les écrans du Mac sont éteints pendant la session, comme sous Windows :
// l'écran virtuel principal devient l'écran principal (en (0, 0), les écrans
// du Mac décalés à sa droite), puis chaque écran du Mac est éteint
// (`CGSConfigureDisplayEnabled`, privé), **un par configuration**, en
// attendant qu'il le soit : plusieurs à la fois, macOS les éteint en retard,
// un à un et dans le désordre, et un écran qui perd ainsi son signal (l'Asus
// XG32UQ de l'auteur) ne revient qu'en le débranchant. Un par un, c'est fait
// en moins d'une demi-seconde chacun ; le rallumage aussi, puis la
// disposition d'avant (principal, places) est remise (essais du 03/11/2026).
//
// Filet de sécurité : les écrans virtuels vivent avec ce processus. Les écrans
// éteints, eux, le restent même s'il s'arrête : la liste et la disposition
// d'avant sont écrites dans `~/Library/Application Support/KyberNow/
// display-off.json` avant de les éteindre, et rallumées au démarrage de
// l'agent suivant (ou par `kybernow-display recover`, qu'Admin lance à son
// démarrage) ; à la fin de l'entrée standard (Admin arrêté), l'agent les
// rallume avant de partir.
//
// Les dimensions échangées sont en pixels. En HiDPI, l'écran prend le mode
// Retina (la moitié en points) : une interface lisible sur un téléphone ou une
// tablette. Dès 4K, l'écran a toutes les échelles de macOS, comme un vrai
// écran 4K (Réglages › Moniteurs : du plus grand texte au plus d'espace) :
// macOS y met celle qu'il recommande (« 2560 × 1440 ») ou celle choisie la
// dernière fois à cette définition ; l'image reste à la définition de
// l'appareil (`virtual-displays.json`, correctif Kyber Mac 0014).

import CoreGraphics
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)

struct Failure: Error { let message: String }

/// File des écrans virtuels : CoreGraphics y rend ses rappels pendant que
/// les requêtes attendent (jamais la file principale, que rien ne fait tourner).
let displayQueue = DispatchQueue(label: "fr.leslignesclaires.kybernow.display")

final class Agent {
    private var virtuals: [Int: CGVirtualDisplay] = [:]
    /// Retina ou non, fixé à la création (le numéro de produit le dit à Kyber).
    private var retina: [CGDirectDisplayID: Bool] = [:]
    /// Mode de chaque écran virtuel (pixels, Hz) et HDR ou non.
    private var modes: [CGDirectDisplayID: (w: Int, h: Int, hz: Int, hdr: Bool)] = [:]
    /// Écrans à toutes les échelles de macOS (4K et plus, voir `scaleList`) :
    /// le bureau suit l'échelle choisie dans Réglages, l'image garde la
    /// définition de l'appareil.
    private var scaled: Set<CGDirectDisplayID> = []
    /// Écrans du Mac éteints par `isolate`, et leur place d'avant.
    private var switchedOff: OffState?
    /// L'écran en plus est posé à gauche (sinon à droite).
    private var extraLeft = false
    private let keeper = WindowKeeper()

    func handle(_ req: [String: Any]) throws -> [String: Any] {
        switch req["cmd"] as? String {
        case "create":
            // Le gardien prend son poste pendant que l'écran virtuel s'allume.
            if !guarded { guarded = startGuard(of: getpid()) }
            return try create(req)
        case "remove":
            remove(try int(req, "slot"))
            writePanels()
            return [:]
        case "isolate": return try isolate(req)
        case "switch_off": return switchOff()
        case "light": return light()
        case "restore": return restore()
        case "state": return try state(req)
        case "set_mode": return try setMode(req)
        case "displays": return ["displays": physicalDisplays()]
        case "set_hdr": return try setHDR(req)
        case "hdr":
            let id = CGDirectDisplayID(try int(req, "id"))
            return ["supported": virtuals.values.contains { $0.displayID == id }, "active": hdrActive(id)]
        case "extend": return try extend(req)
        case "retract": return ["windows": retract()]
        case "ping": return [:]
        default: throw Failure(message: "requête inconnue")
        }
    }

    var empty: Bool { virtuals.isEmpty }

    /// Retire l'écran du rang `slot`. Le dernier écran virtuel : les écrans
    /// du Mac reviennent d'abord. Sans aucun écran, même un instant, macOS
    /// allume l'écran intégré et ne rallume plus les autres (fin de session
    /// du 03/11/2026 : Admin retire les écrans virtuels avant `restore`).
    /// Sert aussi à `create` sur un rang occupé (STMAC-11).
    private func remove(_ slot: Int) {
        guard let old = virtuals[slot] else { return }
        if slot != extraSlot, switchedOff != nil, virtuals.keys.allSatisfy({ $0 == slot || $0 == extraSlot }) {
            _ = restore()
        }
        retina[old.displayID] = nil
        modes[old.displayID] = nil
        scaled.remove(old.displayID)
        virtuals[slot] = nil
    }

    // MARK: création

    private func create(_ req: [String: Any]) throws -> [String: Any] {
        let slot = try int(req, "slot")
        let (w, h, hz) = (try int(req, "width"), try int(req, "height"), try int(req, "refresh"))
        let hidpi = req["hidpi"] as? Bool ?? false
        // Un écran qui suivra la fenêtre de l'app (`set_mode`) : macOS refuse
        // un mode plus grand que la place déclarée ici. Une seule échelle,
        // celle de l'appareil : elle tient d'une taille à l'autre.
        let room = (w: max(w, (req["max_width"] as? NSNumber)?.intValue ?? 0), h: max(h, (req["max_height"] as? NSNumber)?.intValue ?? 0))
        let follows = req["max_width"] != nil
        remove(slot)
        let desc = CGVirtualDisplayDescriptor()
        desc.queue = displayQueue
        desc.name = req["name"] as? String ?? (slot == 0 ? "KyberNow" : "KyberNow \(slot + 1)")
        let allScales = hidpi && w >= scaledFromWidth && !follows
        // Toutes les échelles : macOS dessine jusqu'au double de la définition
        // de l'appareil (« 2560 × 1440 » sur un écran 4K : 5120 × 2880).
        desc.maxPixelsWide = UInt32(allScales ? 2 * w : room.w)
        desc.maxPixelsHigh = UInt32(allScales ? 2 * h : room.h)
        // Taille physique : environ 110 points par pouce, ce que macOS
        // considère comme une densité normale (pas d'agrandissement imposé) ;
        // un écran 4K se présente comme un 27 pouces, macOS y recommande
        // alors « 2560 × 1440 » (essai du 04/11/2026).
        let ppi = allScales ? 163.0 : hidpi ? 220.0 : 110.0
        desc.sizeInMillimeters = CGSize(width: Double(w) / ppi * 25.4, height: Double(h) / ppi * 25.4)
        // Même numéro de série à chaque session : macOS retrouve les réglages
        // de l'écran. À toutes les échelles : un numéro par définition, pour
        // que macOS retienne l'échelle choisie pour chacune.
        // L'écran en plus : un numéro par appareil, macOS le reconnaît quand il revient.
        let own = (req["serial"] as? NSNumber)?.uint32Value
        desc.serialNum = own ?? (allScales ? scaledSerial(slot: slot, width: w, height: h) : 0x4B4E_0001 + UInt32(slot))
        // Fabricant « KN » ; produit : 0x4B31 en 1x, 0x4B32 en Retina. Kyber
        // (correctif server/macos/kyber-patches/0001) y lit l'échelle : un
        // processus déjà lancé ne voit pas le mode d'un écran apparu après lui.
        desc.productID = hidpi ? 0x4B32 : 0x4B31
        desc.vendorID = 0x4B4E
        desc.terminationHandler = { _, _ in FileHandle.standardError.write("écran virtuel retiré par le système\n".data(using: .utf8)!) }
        guard let display = CGVirtualDisplay(descriptor: desc) else {
            throw Failure(message: "macOS refuse de créer l'écran virtuel")
        }
        virtuals[slot] = display
        retina[display.displayID] = hidpi
        modes[display.displayID] = (w, h, hz, false)
        if allScales { scaled.insert(display.displayID) } else { scaled.remove(display.displayID) }
        // La définition pour Kyber avant que l'écran s'allume : Kyber le
        // découvre dès qu'il apparaît.
        writePanels()
        guard display.apply(settings(width: w, height: h, refresh: hz, hidpi: hidpi, allScales: allScales)) else {
            virtuals[slot] = nil
            writePanels()
            throw Failure(message: "macOS refuse le mode \(w) × \(h) à \(hz) Hz")
        }
        // L'écran met un instant à prendre son mode (macOS y met l'échelle
        // retenue pour cet écran, sinon celle qu'il recommande) ; voir `shown`.
        waitUntil(seconds: 3) { CGDisplayBounds(display.displayID).width > 0 }
        return ["id": display.displayID]
    }

    // MARK: isolement

    private func isolate(_ req: [String: Any]) throws -> [String: Any] {
        guard let list = req["screens"] as? [[String: Any]], !list.isEmpty else { throw Failure(message: "aucun écran") }
        let keepOthers = req["keep_others"] as? Bool ?? false
        let ids = try list.map { CGDirectDisplayID(try int($0, "id")) }
        if switchedOff == nil {
            previousOrigins = Dictionary(uniqueKeysWithValues: onlineDisplays().filter { !isVirtual($0) }.map { ($0, CGDisplayBounds($0).origin) })
        }
        // Les écrans virtuels en place (un écran juste créé met un instant à
        // prendre son mode) : leurs échelles en dépendent.
        waitUntil(seconds: 4) { ids.allSatisfy { CGDisplayBounds($0).width > 0 } }
        // Mode Retina d'abord : les positions sont en points.
        // Tous les champs lus avant d'ouvrir la configuration ; et, quoi qu'il
        // arrive, une configuration ouverte est annulée (STMAC-10).
        for screen in list {
            for key in ["id", "width", "height", "x", "y"] { _ = try int(screen, key) }
        }
        var config: CGDisplayConfigRef?
        CGBeginDisplayConfiguration(&config)
        var completed = false
        defer { if !completed { CGCancelDisplayConfiguration(config) } }
        var scales: [Double] = []
        for screen in list {
            let id = CGDirectDisplayID(try int(screen, "id"))
            let hidpi = screen["hidpi"] as? Bool ?? false
            let width = try int(screen, "width")
            if scaled.contains(id) {
                // L'échelle de macOS reste (celle retenue ou recommandée).
                scales.append(scaleOf(id))
            } else if hidpi, let mode = retinaMode(id, width: width, height: try int(screen, "height")) {
                CGConfigureDisplayWithDisplayMode(config, id, mode, nil)
                scales.append(2)
            } else if CGDisplayBounds(id).width > 0 {
                // Modes invisibles d'ici (voir `shown`) : l'échelle d'après ses bornes.
                scales.append(Double(width) / CGDisplayBounds(id).width)
            } else {
                scales.append(1)
            }
        }
        for (i, screen) in list.enumerated() {
            let id = ids[i]
            CGConfigureDisplayOrigin(config, id, toPoints(try int(screen, "x"), own: scales[i], main: scales[0]),
                                     toPoints(try int(screen, "y"), own: scales[i], main: scales[0]))
        }
        var others: [CGDirectDisplayID] = []
        if !keepOthers {
            others = Extinction.toSwitchOff(online: onlineDisplays().filter { !isVirtual($0) }, session: ids, on: Set(activeDisplays()), noted: switchedOff?.ids ?? [])
            // Les écrans du Mac collés à droite des écrans virtuels : l'écran
            // virtuel principal, en (0, 0), devient l'écran principal.
            var right: Int32 = 0
            for (i, screen) in list.enumerated() {
                let x = Double(toPoints((try? int(screen, "x")) ?? 0, own: scales[i], main: scales[0]))
                let w = Double((try? int(screen, "width")) ?? 0) / scales[i]
                right = max(right, Int32((x + w).rounded()))
            }
            // Noté avant de toucher à quoi que ce soit (voir l'en-tête).
            noteOff(others)
            for id in others {
                CGConfigureDisplayOrigin(config, id, right, 0)
                right += Int32(CGDisplayBounds(id).width)
            }
        }
        let err = CGCompleteDisplayConfiguration(config, keepOthers ? .forAppOnly : .forSession)
        completed = true
        guard err == .success else { throw Failure(message: "configuration des écrans refusée (\(err.rawValue))") }
        if !keepOthers {
            waitUntil(seconds: 4) { CGDisplayIsMain(ids[0]) != 0 }
            prepareSwitchOff(others, primary: ids[0], calm: (req["calm_ms"] as? NSNumber)?.doubleValue ?? 0)
            _ = switchOff(opening: true)
        }
        // Il ne reste que les écrans virtuels (ou ils sont actifs), le principal en (0, 0) ; 8 s au plus.
        let lit = keepOthers || keptOn != nil || extinction != nil
        let want = Set(ids)
        waitUntil(seconds: 8) {
            let active = Set(activeDisplays()).subtracting(extraIDs)
            return want.isSubset(of: active) && (lit || active == want) && CGDisplayIsMain(ids[0]) != 0
                && ids.allSatisfy { shown($0) != nil }
        }
        placeExtra()
        let active = Set(activeDisplays()).subtracting(extraIDs)
        let screens: [Any] = ids.enumerated().map { i, id in
            guard active.contains(id), let m = shown(id) else { return NSNull() }
            let b = CGDisplayBounds(id)
            // Positions en pixels, comme celles demandées ; à toutes les
            // échelles, la définition de l'appareil.
            return ["id": id, "width": m.w, "height": m.h, "refresh": m.hz,
                    "x": toPixels(b.origin.x, own: scales[i], main: scales[0]),
                    "y": toPixels(b.origin.y, own: scales[i], main: scales[0])] as [String: Any]
        }
        var answer: [String: Any] = ["screens": screens, "disabled_others": others.filter { !active.contains($0) }.count,
                                     "to_switch_off": extinction?.left.count ?? 0, "scales": scales.map { Int(($0 * 100).rounded()) }]
        // La session continue, les écrans du Mac allumés : Admin le dit.
        if let keptOn { answer["kept_on"] = keptOn.rawValue }
        return answer
    }

    /// Note les écrans `ids` comme éteints, avec leur place d'avant (celle
    /// de la première configuration de la session), sur disque aussi.
    private func noteOff(_ ids: [CGDirectDisplayID]) {
        guard !ids.isEmpty else { return }
        var state = switchedOff ?? OffState(ids: [], origins: [:])
        for id in ids where state.origins[id] == nil {
            state.origins[id] = previousOrigins[id] ?? CGDisplayBounds(id).origin
        }
        state.ids.append(contentsOf: ids.filter { !state.ids.contains($0) })
        switchedOff = state
        _ = state.claim()
    }

    private func prepareSwitchOff(_ ids: [CGDirectDisplayID], primary: CGDirectDisplayID, calm: Double) {
        let screens = MacScreens(primary: primary)
        self.screens = screens
        let tool = runningDisplayTool()
        if let tool, !ids.isEmpty { Journal.write("outil d'écrans : \(tool)") }
        extinction = ids.isEmpty || keptOn != nil ? nil : Extinction(ids, calm: calm / 1000, tool: tool != nil, screens)
    }

    /// Tout pendant l'ouverture, un écran au plus ensuite (`switch_off`), gardien
    /// à son poste (extinction.swift).
    /// Après un doute, plus aucune extinction jusqu'à la fin de la session.
    private func switchOff(opening: Bool = false) -> [String: Any] {
        guard let extinction, let screens else { return keptOn.map { ["kept_on": $0.rawValue] } ?? ["state": "done"] }
        if !guarded { guarded = startGuard(of: getpid()) }
        let step: Extinction.Step
        if guarded {
            let claim = { [self] in switchedOff?.claim() ?? false }
            step = opening ? extinction.run(screens, claim: claim) : extinction.step(screens, claim: claim)
        } else {
            Journal.write("écrans du Mac laissés allumés : pas de gardien")
            step = .kept(.noGuard)
        }
        switch step {
        case .wait: return ["state": "wait"]
        case .more: return ["state": "more"]
        case .done:
            self.extinction = nil
            return ["state": "done"]
        case let .kept(why):
            keptOn = why
            doubtful.formUnion(extinction.doubtful)
            self.extinction = nil
            // Restent à rendre : les places d'avant, et tout écran douteux, que
            // macOS peut encore éteindre en retard.
            if var state = switchedOff {
                state.ids = Extinction.stillOwed(state.ids, on: Set(activeDisplays()), doubtful: doubtful)
                state.doubtful = doubtful
                switchedOff = state
                _ = state.claim()
            }
            return ["kept_on": why.rawValue]
        }
    }

    /// `light` : l'appareil n'a reçu aucune image, les écrans du Mac reviennent
    /// et restent allumés jusqu'à la fin de la session.
    private func light() -> [String: Any] {
        (keptOn, extinction) = (.noPicture, nil)
        guard var state = switchedOff, let screens else { return [:] }
        for id in Extinction.stillOwed(state.ids, on: Set(activeDisplays()), doubtful: doubtful).reversed()
        where Extinction.change(id, on: true, screens) != .done { doubtful.insert(id) }
        state.ids = Extinction.stillOwed(state.ids, on: Set(activeDisplays()), doubtful: doubtful)
        state.doubtful = doubtful
        switchedOff = state
        _ = state.claim()
        return [:]
    }

    private var extinction: Extinction?
    private var screens: MacScreens?
    /// Pourquoi les écrans du Mac sont restés allumés pendant cette session.
    private var keptOn: KeptOn?
    /// Écrans que macOS n'a pas confirmés : rendus à la fin, même allumés.
    private var doubtful: Set<CGDirectDisplayID> = []
    /// Le gardien de cet agent est à son poste.
    private var guarded = false

    /// Places des écrans du Mac avant la première configuration de la session.
    private var previousOrigins: [CGDirectDisplayID: CGPoint] = [:]

    private func restore() -> [String: Any] {
        if let state = switchedOff {
            // Sous le verrou : un nouvel Admin peut vouloir les rendre au même moment.
            _ = OffState.locked { state.switchOn() }
            switchedOff = nil
            placeExtra()
        }
        (keptOn, extinction, screens) = (nil, nil, nil)
        doubtful = []
        return ["exit": virtuals.isEmpty]
    }

    /// macOS répond de nouveau après s'être figé : personne n'attend plus cette
    /// session. Du calme d'abord, puis les écrans reviennent, une fois.
    func thawed() {
        Journal.write("macOS répond de nouveau")
        let screens = MacScreens()
        var last = screens.layout(), calm = 0.0, waited = 0.0
        while calm < Extinction.quiet, waited < 10 {
            screens.pause(0.25)
            waited += 0.25
            let seen = screens.layout()
            calm = seen == last ? calm + 0.25 : 0
            last = seen
        }
        shutdown()
    }

    /// Admin s'est arrêté (fin de l'entrée standard) : les écrans du Mac reviennent.
    func shutdown() {
        _ = restore()
        clearPanels()
    }

    // MARK: veille et modes

    private func state(_ req: [String: Any]) throws -> [String: Any] {
        let ids = (req["ids"] as? [Any] ?? []).compactMap { ($0 as? NSNumber).map { CGDirectDisplayID($0.uint32Value) } }
        // La veille d'Admin, chaque seconde : c'est elle qui mesure le calme.
        if let extinction, let screens { extinction.look(screens) }
        // L'écran en plus n'est ni de la session, ni un écran du Mac rallumé.
        let active = activeDisplays().filter { !extraIDs.contains($0) || ids.contains($0) }
        let modes: [[String: Int]] = ids.map { id in
            guard active.contains(id), let m = shown(id) else { return ["width": 0, "height": 0, "refresh": 0] }
            return ["width": m.w, "height": m.h, "refresh": m.hz]
        }
        let virtualIds = Set(virtuals.values.map(\.displayID))
        return ["modes": modes, "displays": active.count, "others": active.filter { !virtualIds.contains($0) }.count]
    }

    private func setMode(_ req: [String: Any]) throws -> [String: Any] {
        let id = CGDirectDisplayID(try int(req, "id"))
        let (w, h, hz) = (try int(req, "width"), try int(req, "height"), try int(req, "refresh"))
        guard let display = virtuals.values.first(where: { $0.displayID == id }) else { throw Failure(message: "écran virtuel inconnu") }
        // Retina comme à la création : Kyber le lit dans le numéro de produit.
        let hidpi = retina[id] ?? false
        let hdr = modes[id]?.hdr ?? false
        let allScales = scaled.contains(id)
        guard display.apply(settings(width: w, height: h, refresh: hz, hidpi: hidpi, hdr: hdr, allScales: allScales)) else {
            throw Failure(message: "macOS refuse le mode \(w) × \(h) à \(hz) Hz")
        }
        modes[id] = (w, h, hz, hdr)
        if allScales {
            // L'échelle reste celle de macOS ; l'image suit la nouvelle définition.
            waitUntil(seconds: 3) { shown(id) != nil }
            writePanels()
            return ["width": w, "height": h, "refresh": shown(id)?.hz ?? hz]
        }
        // Les modes d'un écran apparu après la première requête de ce
        // processus ne se voient pas d'ici (voir `shown`) : macOS prend alors
        // de lui-même le mode déclaré.
        if CGDisplayCopyDisplayMode(id) != nil {
            waitUntil(seconds: 3) { matchingMode(id, width: w, height: h, hidpi: hidpi) != nil }
            if let mode = matchingMode(id, width: w, height: h, hidpi: hidpi) {
                configure { c in CGConfigureDisplayWithDisplayMode(c, id, mode, nil) }
            }
            waitUntil(seconds: 3) { CGDisplayCopyDisplayMode(id)?.pixelWidth == w }
        }
        guard let m = shown(id) else { return ["width": 0, "height": 0, "refresh": 0] }
        return ["width": m.w, "height": m.h, "refresh": m.hz]
    }

    // MARK: écran en plus

    private var extraIDs: Set<CGDirectDisplayID> { Set(virtuals[extraSlot].map { [$0.displayID] } ?? []) }

    /// Crée l'écran en plus à côté de ceux qui sont allumés, sans toucher aux
    /// autres (extra.swift).
    private func extend(_ req: [String: Any]) throws -> [String: Any] {
        // Des écrans du Mac s'éteignent encore : rien ne s'ajoute en même temps (extinction.swift).
        guard extinction == nil else { throw Failure(message: "les écrans du Mac s'éteignent encore") }
        _ = retract()
        let before = keeper.places()
        var asked = req
        asked["slot"] = extraSlot
        let created = try create(asked)
        extraLeft = req["left"] as? Bool ?? false
        guard let display = virtuals[extraSlot] else { return created }
        let id = display.displayID
        waitUntil(seconds: 8) { activeDisplays().contains(id) && shown(id) != nil }
        guard activeDisplays().contains(id), let m = shown(id) else {
            remove(extraSlot)
            keeper.settle(before, seconds: settleSeconds, screens: { activeDisplays().filter { $0 != id }.map(CGDisplayBounds) })
            throw Failure(message: "macOS n'a pas activé l'écran en plus")
        }
        placeExtra()
        keeper.start(id, before: before)
        let b = CGDisplayBounds(id)
        return ["id": id, "width": m.w, "height": m.h, "refresh": m.hz, "x": Int(b.minX), "y": Int(b.minY)]
    }

    /// Retire l'écran en plus, ses fenêtres d'abord.
    private func retract() -> Int {
        guard let id = virtuals[extraSlot]?.displayID else { return 0 }
        let moved = keeper.bringBack(others: activeDisplays().filter { $0 != id }.map(CGDisplayBounds))
        let before = keeper.places()
        remove(extraSlot)
        writePanels()
        waitUntil(seconds: 3) { !activeDisplays().contains(id) }
        return moved + keeper.settle(before, seconds: settleSeconds, screens: { activeDisplays().map(CGDisplayBounds) })
    }

    /// (Re)pose l'écran en plus contre les écrans allumés : à sa création, et
    /// quand une session les change.
    private func placeExtra() {
        guard let id = virtuals[extraSlot]?.displayID else { return }
        let others = activeDisplays().filter { $0 != id }
        guard !others.isEmpty else { return }
        let main = CGDisplayBounds(others.contains(CGMainDisplayID()) ? CGMainDisplayID() : others[0])
        let at = beside(others.map(CGDisplayBounds), main: main, size: CGDisplayBounds(id).size, left: extraLeft)
        if CGDisplayBounds(id).origin == at { return }
        configure { c in CGConfigureDisplayOrigin(c, id, Int32(at.x), Int32(at.y)) }
        waitUntil(seconds: 2) { CGDisplayBounds(id).origin == at }
    }

    // MARK: HDR

    /// Passe un écran virtuel en HDR ou en SDR (même mode, autre fonction de
    /// transfert) et attend que macOS le confirme (2 s au plus).
    private func setHDR(_ req: [String: Any]) throws -> [String: Any] {
        let id = CGDirectDisplayID(try int(req, "id"))
        let on = req["on"] as? Bool ?? false
        guard let display = virtuals.values.first(where: { $0.displayID == id }), let m = modes[id] else {
            return ["supported": false, "before": false, "active": false]
        }
        let before = hdrActive(id)
        if before != on {
            let hidpi = retina[id] ?? false
            let allScales = scaled.contains(id)
            let kept = CGDisplayCopyDisplayMode(id)
            guard display.apply(settings(width: m.w, height: m.h, refresh: m.hz, hidpi: hidpi, hdr: on, allScales: allScales)) else {
                throw Failure(message: "macOS refuse le HDR de l'écran virtuel")
            }
            modes[id] = (m.w, m.h, m.hz, on)
            waitUntil(seconds: 2) { hdrActive(id) == on }
            // Le changement de mode peut faire changer l'échelle : celle d'avant revient.
            if allScales, let k = kept, let mode = sameMode(id, as: k) {
                configure { c in CGConfigureDisplayWithDisplayMode(c, id, mode, nil) }
            } else if !allScales, hidpi, let mode = retinaMode(id, width: m.w, height: m.h) {
                configure { c in CGConfigureDisplayWithDisplayMode(c, id, mode, nil) }
            }
        }
        return ["supported": true, "before": before, "active": hdrActive(id)]
    }

    // MARK: échelles

    /// Définition de l'appareil d'un écran à toutes les échelles.
    private func panel(_ id: CGDirectDisplayID) -> (Int, Int)? {
        guard scaled.contains(id), let m = modes[id] else { return nil }
        return (m.w, m.h)
    }

    /// Pixels de l'appareil par point du bureau (3840 / 2560 = 1,5).
    private func scaleOf(_ id: CGDirectDisplayID) -> Double {
        let b = CGDisplayBounds(id)
        guard let (w, _) = panel(id), b.width > 0 else { return 2 }
        return Double(w) / b.width
    }

    /// Le mode d'un écran virtuel tel que l'appareil le reçoit (pixels de
    /// l'appareil, fréquence). Un processus ne voit pas le mode d'un écran
    /// apparu après sa première requête à macOS : `CGDisplayCopyDisplayMode`
    /// y reste vide, et `CGDisplayCopyAllDisplayModes` aussi, alors que ses
    /// bornes suivent (le 2e écran d'une session multi-écrans : essai du
    /// 04/11/2026, un autre processus le voyait en « 2560 × 1440 »). Un écran
    /// en place a donc des bornes, et son mode est celui demandé ; la
    /// fréquence vient de macOS quand il la donne.
    private func shown(_ id: CGDirectDisplayID) -> (w: Int, h: Int, hz: Int)? {
        guard CGDisplayBounds(id).width > 0, let m = modes[id] else { return nil }
        let cg = CGDisplayCopyDisplayMode(id)
        let hz = cg.map { Int($0.refreshRate.rounded()) }.flatMap { $0 > 0 ? $0 : nil } ?? m.hz
        if let cg, !scaled.contains(id) { return (cg.pixelWidth, cg.pixelHeight, hz) }
        return (m.w, m.h, hz)
    }

    /// Pour Kyber (correctif Mac 0014) : la définition de l'appareil de chaque
    /// écran à toutes les échelles, dans `virtual-displays.json`.
    private func writePanels() {
        let live = Set(virtuals.values.map(\.displayID))
        var out: [String: [String: Int]] = [:]
        for id in scaled where live.contains(id) {
            if let (w, h) = panel(id) { out[String(id)] = ["width": w, "height": h] }
        }
        writePanelFile(out)
    }

    func clearPanels() {
        writePanelFile([:])
    }

    // MARK: écrans du Mac

    /// Écrans du Mac pour le partage, à la définition de leur dalle : un écran
    /// 4K en mode « agrandi » (bureau de 3008 × 1692 points) est dessiné par
    /// macOS sur une image de 6016 × 3384, puis réduit ; on le présente comme
    /// l'écran 4K qu'il est (mode natif). Place à la même échelle.
    private func physicalDisplays() -> [[String: Any]] {
        activeDisplays().filter { !isVirtual($0) }.map { id in
            let b = CGDisplayBounds(id)
            let m = CGDisplayCopyDisplayMode(id)
            let (w, h) = nativeSize(id) ?? (m?.pixelWidth ?? Int(b.width), m?.pixelHeight ?? Int(b.height))
            let scale = b.width > 0 ? Double(w) / b.width : 1
            return ["id": id, "x": Int((b.origin.x * scale).rounded()), "y": Int((b.origin.y * scale).rounded()), "width": w,
                    "height": h, "refresh": Int((m?.refreshRate ?? 60).rounded()),
                    "primary": CGDisplayIsMain(id) != 0]
        }
    }

    /// Définition de la dalle : le mode que macOS marque natif
    /// (`kDisplayModeNativeFlag`), sinon le plus grand mode en 1x.
    private func nativeSize(_ id: CGDirectDisplayID) -> (Int, Int)? {
        let options = [kCGDisplayShowDuplicateLowResolutionModes: true] as CFDictionary
        guard let modes = CGDisplayCopyAllDisplayModes(id, options) as? [CGDisplayMode], !modes.isEmpty else { return nil }
        let nativeFlag: UInt32 = 0x0200_0000
        if let native = modes.first(where: { $0.ioFlags & nativeFlag != 0 }) {
            return (native.pixelWidth, native.pixelHeight)
        }
        return modes.filter { $0.pixelWidth == $0.width }.max { $0.pixelWidth * $0.pixelHeight < $1.pixelWidth * $1.pixelHeight }
            .map { ($0.pixelWidth, $0.pixelHeight) }
    }

    private func isVirtual(_ id: CGDirectDisplayID) -> Bool {
        virtuals.values.contains { $0.displayID == id } || CGDisplayVendorNumber(id) == 0x4B4E
    }
}

/// Réglages d'un écran virtuel de `width` × `height` pixels. En HiDPI, le mode
/// est déclaré en points (la moitié) : macOS en fait alors le mode Retina sur
/// `width` × `height` pixels. Déclaré en pixels, macOS prendrait le double
/// (2868 points sur 5736 pixels), et son mode « moitié » n'est pas utilisable
/// pour le bureau (essais du 03/11/2026).
func settings(width w: Int, height h: Int, refresh hz: Int, hidpi: Bool, hdr: Bool = false, allScales: Bool = false) -> CGVirtualDisplaySettings {
    let s = CGVirtualDisplaySettings()
    s.hiDPI = hidpi ? 1 : 0
    // HDR : fonction de transfert 1 (voir CGVirtualDisplayPrivate.h).
    let sizes = allScales ? scaleList(width: w, height: h) : [hidpi ? (w / 2, h / 2) : (w, h)]
    s.modes = sizes.map { CGVirtualDisplayMode(width: UInt32($0.0), height: UInt32($0.1), refreshRate: Double(hz), transferFunction: hdr ? 1 : 0) }
    return s
}

/// À partir de cette largeur (4K), l'écran virtuel a toutes les échelles de
/// macOS, comme un vrai écran 4K ; en dessous (téléphones, tablettes), le
/// mode Retina seul, qui leur va mieux que la recommandation de macOS.
let scaledFromWidth = 3840

/// Échelles d'un écran de `width` × `height` pixels, en points (Retina : le
/// double en pixels) : du plus grand texte au plus d'espace, comme macOS les
/// propose pour un écran 4K (1280, 1600, 1920, 2400, 2560, 3008, 3360, 3840).
func scaleList(width w: Int, height h: Int) -> [(Int, Int)] {
    var out: [(Int, Int)] = []
    for f in [1.0 / 3, 5.0 / 12, 0.5, 0.625, 2.0 / 3, 47.0 / 60, 0.875, 1.0] {
        let pw = Int((Double(w) * f / 2).rounded()) * 2, ph = Int((Double(h) * f / 2).rounded()) * 2
        if !out.contains(where: { $0.0 == pw }) { out.append((pw, ph)) }
    }
    return out
}

/// Numéro de série d'un écran à toutes les échelles : sa place et sa
/// définition (macOS retient l'échelle choisie par numéro de série).
func scaledSerial(slot: Int, width w: Int, height h: Int) -> UInt32 {
    0x8000_0000 | UInt32(slot & 7) << 26 | UInt32((w / 2) & 0x1FFF) << 13 | UInt32((h / 2) & 0x1FFF)
}

/// Le mode de l'écran pareil à `m` (même bureau, mêmes pixels).
func sameMode(_ id: CGDirectDisplayID, as m: CGDisplayMode) -> CGDisplayMode? {
    let options = [kCGDisplayShowDuplicateLowResolutionModes: kCFBooleanTrue] as CFDictionary
    let modes = CGDisplayCopyAllDisplayModes(id, options) as? [CGDisplayMode] ?? []
    return modes.first { $0.isUsableForDesktopGUI() && $0.width == m.width && $0.height == m.height && $0.pixelWidth == m.pixelWidth }
}

/// `~/Library/Application Support/KyberNow/virtual-displays.json`, que lit Kyber.
func writePanelFile(_ panels: [String: [String: Int]]) {
    let dir = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/KyberNow")
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    guard let data = try? JSONSerialization.data(withJSONObject: panels, options: [.sortedKeys]) else { return }
    try? data.write(to: dir.appendingPathComponent("virtual-displays.json"), options: .atomic)
}

/// L'écran est-il en HDR ? (`SLSDisplayIsHDRModeEnabled`, privée.)
func hdrActive(_ id: CGDirectDisplayID) -> Bool {
    typealias Fn = @convention(c) (UInt32) -> Bool
    guard let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "SLSDisplayIsHDRModeEnabled") else { return false }
    return unsafeBitCast(sym, to: Fn.self)(id)
}

/// Une place de l'appareil (pixels) en points du bureau. Devant l'écran
/// principal (place positive), l'écart se compte en écrans de la taille du
/// principal ; derrière (négative), en écrans de la taille de celui qu'on
/// place : un écran collé à gauche du principal le reste quelles que soient
/// les deux échelles (4K à 150 % à gauche d'un 4K à 150 % : −3840 → −2560).
func toPoints(_ px: Int, own: Double, main: Double) -> Int32 {
    Int32((Double(px) / (px < 0 ? own : main)).rounded())
}

/// L'inverse de `toPoints` : une place du bureau (points) en pixels de l'appareil.
func toPixels(_ pt: CGFloat, own: Double, main: Double) -> Int {
    Int((Double(pt) * (pt < 0 ? own : main)).rounded())
}

/// Mode Retina de l'écran : `width` × `height` pixels, la moitié en points.
func retinaMode(_ id: CGDirectDisplayID, width: Int, height: Int) -> CGDisplayMode? {
    matchingMode(id, width: width, height: height, hidpi: true)
}

/// Mode de `width` × `height` pixels, en Retina (la moitié en points) ou non.
func matchingMode(_ id: CGDirectDisplayID, width: Int, height: Int, hidpi: Bool) -> CGDisplayMode? {
    let options = [kCGDisplayShowDuplicateLowResolutionModes: kCFBooleanTrue] as CFDictionary
    let modes = CGDisplayCopyAllDisplayModes(id, options) as? [CGDisplayMode] ?? []
    return modes.first {
        $0.isUsableForDesktopGUI() && $0.pixelWidth == width && $0.pixelHeight == height && $0.width * (hidpi ? 2 : 1) == width
    }
}

/// Une configuration d'écrans « pour ce programme seulement ».
func configure(_ change: (CGDisplayConfigRef?) -> Void) {
    var config: CGDisplayConfigRef?
    CGBeginDisplayConfiguration(&config)
    change(config)
    CGCompleteDisplayConfiguration(config, .forAppOnly)
}

/// Journal des écrans éteints et rendus : sur la sortie d'erreur (journal de
/// la Station), et dans `display-journal.log`, forcé sur le disque avant
/// chaque appel. macOS peut se figer pendant l'appel : la ligne d'avant doit y être.
enum Journal {
    /// À côté de la liste des écrans éteints (dans un dossier à part pendant les essais).
    static var file: URL { OffState.file.deletingLastPathComponent().appendingPathComponent("display-journal.log") }
    /// Au-delà, le fichier devient `display-journal.log.1`.
    static let most = 256 * 1024

    /// `sync` : sur le disque avant de continuer (la ligne d'avant un appel).
    static func write(_ text: String, sync: Bool = false) {
        let time = ISO8601DateFormatter.string(from: Date(), timeZone: .current, formatOptions: [.withInternetDateTime, .withFractionalSeconds])
        let line = "\(time) \(text)\n"
        fputs("écrans : " + line, stderr)
        append(line, to: file, most: most, sync: sync)
    }

    static func append(_ line: String, to file: URL, most: Int, sync: Bool = true) {
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        var info = stat()
        if stat(file.path, &info) == 0, info.st_size > most { rename(file.path, file.path + ".1") }
        let fd = open(file.path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0o600)
        guard fd >= 0 else { return }
        defer { close(fd) }
        let bytes = Array(line.utf8)
        _ = Darwin.write(fd, bytes, bytes.count)
        // `fsync` seul laisse la ligne dans le cache du disque.
        if sync, fcntl(fd, F_FULLFSYNC) != 0 { fsync(fd) }
    }

    /// L'écran, sans son numéro de série : « 3 (intégré, 3024 × 1964, 610-a050) ».
    static func name(_ id: CGDirectDisplayID) -> String {
        let m = CGDisplayCopyDisplayMode(id)
        return describe(id, builtIn: CGDisplayIsBuiltin(id) != 0, width: m?.pixelWidth ?? 0, height: m?.pixelHeight ?? 0,
                        vendor: CGDisplayVendorNumber(id), model: CGDisplayModelNumber(id))
    }

    static func describe(_ id: UInt32, builtIn: Bool, width: Int, height: Int, vendor: UInt32, model: UInt32) -> String {
        let size = width > 0 ? "\(width) × \(height)" : "sans image"
        return "\(id) (\(builtIn ? "intégré" : "externe"), \(size), \(String(vendor, radix: 16))-\(String(model, radix: 16)))"
    }

    /// Ce que l'appel a donné : fait, refusé, ou pas confirmé.
    static func outcome(on: Bool, done: Bool, error: Int32, ms: Int) -> String {
        if error != 0 { return "refusé par macOS (erreur \(error)) après \(ms) ms" }
        return done ? "\(on ? "rallumé" : "éteint") en \(ms) ms" : "toujours \(on ? "éteint" : "allumé") après \(ms) ms"
    }
}

/// Écrans du Mac éteints pendant la session et leur place d'avant, aussi
/// écrits sur disque pour les rallumer si l'agent s'arrête (voir l'en-tête).
struct OffState {
    var ids: [CGDirectDisplayID]
    var origins: [CGDirectDisplayID: CGPoint]
    /// Ceux que macOS n'a pas confirmés : rallumés même s'ils semblent l'être.
    var doubtful: Set<CGDirectDisplayID> = []
    /// L'agent qui les a éteints : tant qu'il vit, lui seul les rend.
    var agent = ProcessMark.me
    /// L'affichage de macOS à ce moment-là : s'il a redémarré, tout est rallumé.
    var desktop = OffState.desktopNow

    /// `KYBERNOW_DISPLAY_OFF_FILE` : l'essai du gardien (`self-test`).
    nonisolated(unsafe) static var file = URL(fileURLWithPath: ProcessInfo.processInfo.environment["KYBERNOW_DISPLAY_OFF_FILE"]
        ?? NSHomeDirectory() + "/Library/Application Support/KyberNow/display-off.json")

    var isEmpty: Bool { ids.isEmpty && origins.isEmpty }

    /// Sous le verrou (`OffState.locked`).
    func save() {
        let body: [String: Any] = [
            "ids": ids,
            "doubtful": doubtful.sorted(),
            "agent": Int(agent.pid),
            "agent_started": agent.started,
            "desktop": Int(desktop?.pid ?? 0),
            "desktop_started": desktop?.started ?? 0,
            "origins": Dictionary(uniqueKeysWithValues: origins.map { ("\($0.key)", [Int($0.value.x), Int($0.value.y)]) }),
        ]
        try? FileManager.default.createDirectory(at: Self.file.deletingLastPathComponent(), withIntermediateDirectories: true)
        // Écrit puis renommé : une coupure ne laisse pas un fichier illisible,
        // qui empêcherait de rallumer les écrans (STMAC-12).
        try? JSONSerialization.data(withJSONObject: body).write(to: Self.file, options: .atomic)
    }

    static func load() -> OffState? {
        guard let data = try? Data(contentsOf: file),
              let body = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        let ids = (body["ids"] as? [NSNumber] ?? []).map { CGDirectDisplayID($0.uint32Value) }
        var origins: [CGDirectDisplayID: CGPoint] = [:]
        for (k, v) in body["origins"] as? [String: [Int]] ?? [:] where v.count == 2 {
            if let id = UInt32(k) { origins[id] = CGPoint(x: v[0], y: v[1]) }
        }
        // Sans numéro (Station d'avant) : son agent est parti.
        let agent = ProcessMark(pid: pid_t((body["agent"] as? NSNumber)?.int32Value ?? 0), started: (body["agent_started"] as? NSNumber)?.int64Value ?? 0)
        let doubtful = Set((body["doubtful"] as? [NSNumber] ?? []).map { CGDirectDisplayID($0.uint32Value) })
        let desktop = (body["desktop"] as? NSNumber).flatMap { $0.int32Value > 0 ? ProcessMark(pid: $0.int32Value, started: (body["desktop_started"] as? NSNumber)?.int64Value ?? 0) : nil }
        return OffState(ids: ids, origins: origins, doubtful: doubtful, agent: agent, desktop: desktop)
    }

    /// Rallume les écrans un par un (le dernier éteint d'abord), remet leur
    /// place, puis efface le fichier.
    func switchOn() {
        var frozen = false
        // Le fichier d'un autre agent bien vivant n'est pas à nous ; et si macOS
        // s'est figé, il reste pour le prochain essai.
        defer { if !frozen, !Self.heldByOther { try? FileManager.default.removeItem(at: Self.file) } }
        // Rien de noté : macOS n'est pas dérangé.
        guard !isEmpty else { return }
        // Déjà allumés (session très courte, ou rendus entre-temps) : pas redemandés.
        let owed = Extinction.stillOwed(ids, on: Set(activeDisplays()), doubtful: doubtful)
        Journal.write("retour des écrans du Mac : \(owed.count)")
        let screens = MacScreens()
        for id in owed.reversed() where !frozen { frozen = Extinction.change(id, on: true, screens) == .slow }
        if frozen { return }
        let begun = DispatchTime.now().uptimeNanoseconds
        Journal.write("places d'avant : remises…", sync: true)
        var config: CGDisplayConfigRef?
        CGBeginDisplayConfiguration(&config)
        for (id, o) in origins where onlineDisplays().contains(id) {
            CGConfigureDisplayOrigin(config, id, Int32(o.x), Int32(o.y))
        }
        let applied = CGCompleteDisplayConfiguration(config, .forSession)
        Journal.write("places d'avant : erreur \(applied.rawValue), \(Int((DispatchTime.now().uptimeNanoseconds - begun) / 1_000_000)) ms")
    }
}

func onlineDisplays() -> [CGDirectDisplayID] {
    var ids = [CGDirectDisplayID](repeating: 0, count: 32)
    var n: UInt32 = 0
    CGGetOnlineDisplayList(32, &ids, &n)
    return Array(ids.prefix(Int(n)))
}

func activeDisplays() -> [CGDirectDisplayID] {
    var ids = [CGDirectDisplayID](repeating: 0, count: 32)
    var n: UInt32 = 0
    CGGetActiveDisplayList(32, &ids, &n)
    return Array(ids.prefix(Int(n)))
}

func waitUntil(seconds: Double, _ done: () -> Bool) {
    let deadline = Date().addingTimeInterval(seconds)
    while !done() && Date() < deadline { usleep(100_000) }
}

func int(_ dict: [String: Any], _ key: String) throws -> Int {
    guard let n = dict[key] as? NSNumber else { throw Failure(message: "« \(key) » manquant") }
    return n.intValue
}

func reply(_ body: [String: Any]) {
    var data = (try? JSONSerialization.data(withJSONObject: body)) ?? Data("{\"ok\":false}".utf8)
    data.append(0x0A)
    // stdio plutôt que FileHandle : un tube fermé (Admin parti) rend une
    // erreur (SIGPIPE ignoré) au lieu d'une exception qui tue l'agent avant
    // qu'il rallume les écrans du Mac (STMAC-02).
    _ = data.withUnsafeBytes { fwrite($0.baseAddress, 1, $0.count, stdout) }
    fflush(stdout)
}

// Un tube fermé ne tue pas l'agent (STMAC-02) : l'écriture échoue, c'est tout.
signal(SIGPIPE, SIG_IGN)

/// Commande ponctuelle : `nil` si `command` n'en est pas une. Toute commande
/// donnée en argument passe par ici : une commande inconnue est une erreur,
/// jamais le mode agent, qui rallumait les écrans et sortait en « réussite »
/// (`lock` manquait à la liste : STMAC-01).
func oneShot(_ command: String, _ rest: [String]) throws -> [String: Any]? {
    switch command {
    case "audio": return try audioCommand(rest)
    case "self-test": return try selfTest()
    case "guard": return try guardAgent(rest)
    case "stuck-reading": return try stuckReading()
    default: return try appsCommand(command, rest)
    }
}

/// Le journal des écrans, dans un dossier à part : aucun écran n'est touché.
func journalSelfTest() throws {
    let cases = [
        (Journal.describe(3, builtIn: true, width: 3024, height: 1964, vendor: 0x610, model: 0xA050), "3 (intégré, 3024 × 1964, 610-a050)"),
        (Journal.outcome(on: false, done: true, error: 0, ms: 312), "éteint en 312 ms"),
        (Journal.outcome(on: true, done: false, error: 0, ms: 4003), "toujours éteint après 4003 ms"),
        (Journal.outcome(on: false, done: false, error: 1001, ms: 2), "refusé par macOS (erreur 1001) après 2 ms"),
    ]
    for (got, want) in cases where got != want { throw Failure(message: "journal des écrans : « \(got) » au lieu de « \(want) »") }
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("kybernow-journal-\(getpid())")
    defer { try? FileManager.default.removeItem(at: dir) }
    let file = dir.appendingPathComponent("journal.log")
    for line in ["un\n", "deux\n", "trois\n"] { Journal.append(line, to: file, most: 5) }
    let now = try? String(contentsOf: file, encoding: .utf8), before = try? String(contentsOf: dir.appendingPathComponent("journal.log.1"), encoding: .utf8)
    guard now == "trois\n", before == "un\ndeux\n" else { throw Failure(message: "journal des écrans : lignes perdues") }
}

/// `kybernow-display self-test` (build.sh) : les commandes ponctuelles
/// qu'Admin lance sont bien reconnues, et le choix de la sortie à rendre.
func selfTest() throws -> [String: Any] {
    // Commandes lancées par Admin (`lend_sys.rs`, `audio/mod.rs`, `launch.rs`) :
    // chacune doit être reconnue (une erreur de ses arguments est une réponse).
    for command in ["apps", "launch", "close", "locked", "lock", "icon", "front", "window"] where !isAppsCommand(command) {
        throw Failure(message: "commande « \(command) » inconnue de l'agent")
    }
    try audioSelfTest()
    try extraSelfTest()
    try deskSelfTest()
    try journalSelfTest()
    let costs = try extinctionSelfTest()
    return ["checked": true, "costs_ms": costs]
}

if CommandLine.arguments.count > 1, CommandLine.arguments[1] != "recover" {
    let command = CommandLine.arguments[1]
    let rest = Array(CommandLine.arguments.dropFirst(2))
    do {
        guard var body = try oneShot(command, rest) else {
            reply(["ok": false, "error": "commande inconnue : \(command)"])
            exit(2)
        }
        body["ok"] = true
        reply(body)
        exit(0)
    } catch let f as Failure {
        reply(["ok": false, "error": f.message])
    } catch {
        reply(["ok": false, "error": "\(error)"])
    }
    exit(1)
}

// Écrans laissés éteints par un agent arrêté en route : rallumés d'abord.
// `kybernow-display recover` ne fait que cela (Admin le lance à son démarrage).
if CommandLine.arguments.count > 1, CommandLine.arguments[1] == "recover" {
    recoverOnce("recover")
    reply(["ok": true])
    exit(0)
}

// Mode agent (lancé par Admin, sans argument). Son propre groupe de
// processus : launchd, qui arrête Admin avec tout son groupe (Redémarrer,
// mise à jour, désinstallation), ne tue pas l'agent ; il voit alors la fin
// de son entrée et rallume les écrans du Mac (STMAC-02).
setpgid(0, 0)

let agent = Agent()
/// Tout ce qui touche aux écrans passe par là, une chose à la fois.
let desk = Desk()
desk.thawed = {
    agent.thawed()
    exit(0)
}
desk.abandoned = yieldToGuard
/// Le temps laissé à macOS, toujours moins que ce qu'Admin attend
/// (`agent_pipe.rs`, `agent_backend.rs`) : c'est l'agent qui dit « figé ».
func patience(_ command: String?) -> Double {
    switch command {
    case _ where isReading(command): 4
    case "isolate", "restore", "remove", "switch_off", "light": 30
    default: 20
    }
}

/// Admin s'arrête : les écrans du Mac reviennent, macOS retire les écrans
/// virtuels. Figé : on reste là sans rien demander ; `thawed` finira, ou le
/// gardien si ce n'est qu'une lecture qui ne revient pas.
func leave() {
    if desk.run(30, { agent.shutdown() }) != nil { exit(0) }
    Journal.write("macOS ne répond pas : l'agent attend sans insister")
}
var signalSources: [DispatchSourceSignal] = []
for sig in [SIGTERM, SIGINT, SIGHUP] {
    signal(sig, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: sig, queue: .global())
    source.setEventHandler { leave() }
    source.resume()
    signalSources.append(source)
}

_ = desk.run(20) { recoverScreens("agent suivant") }
while let line = readLine() {
    guard let data = line.data(using: .utf8), let req = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else {
        reply(["ok": false, "error": "requête illisible"])
        continue
    }
    let command = req["cmd"] as? String
    let answer = desk.run(patience(command), changes: !isReading(command), owes: owesScreens(command)) { Result { try agent.handle(req) } }
    switch answer {
    case nil:
        reply(["ok": false, "frozen": true, "error": "macOS ne répond pas"])
    case var .success(body)?:
        let exitAfter = body.removeValue(forKey: "exit") as? Bool ?? false
        body["ok"] = true
        reply(body)
        if exitAfter { exit(0) }
    case let .failure(error)?:
        reply(["ok": false, "error": (error as? Failure)?.message ?? "\(error)"])
    }
}
leave()
dispatchMain()
