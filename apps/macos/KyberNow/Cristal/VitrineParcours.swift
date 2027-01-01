#if DEBUG
// Les premiers pas, posés pour la vitrine : ajouter, rejoindre, compte,
// bienvenue, mises à jour. Les valeurs sont celles des maquettes.

import KyberKit
import SwiftUI

@MainActor
enum VitrineParcours {
    private static var fr: Bool { LanguageChoice.effective == "fr" }
    private static var salon: String { fr ? "PC du salon" : "Living room PC" }
    private static let print = "sha256:7f3a09c2e41b5d60b21d6e0790afc3487f3a09c2e41b5d60b21d6e0790afc348"

    #if !os(tvOS)
    /// Rien d'ouvert par-dessus l'accueil.
    static func rest(_ app: AppModel) {
        Available.searching = true
        let j = app.journey, store = app.store
        FoundComputers.demo = []
        j.close()
        app.welcome.hide()
        #if os(macOS)
        app.updateReady = false
        app.lendBack = nil
        UpdateChannels.shared.available = nil
        UpdateChannels.shared.news = []
        #endif
        (app.lending, app.borrowPassword) = (nil, nil)
        for c in app.borrowed.computers { app.borrowed.remove(c) }
        (app.welcome.away, store.stationNotice, store.stationConfirm) = (nil, nil, nil)
        store.stationTasks = [:]
        store.stationBannerFollow = []
    }
    #endif

    /// Faux : cet écran n'est pas ici.
    static func pose(_ id: String, _ app: AppModel, _ d: VitrineData) -> Bool {
        let j = app.journey, store = app.store

        func nobody() { app.accounts.setDemo(name: "", email: "") }
        func share(_ code: String = "", _ e: ShareJoinError? = nil) {
            #if os(macOS)
            let m = ShareJoinModel { DisplayInfo.shareScreen(nil) }
            #elseif os(tvOS)
            let m = ShareJoinModel { ShareScreen(pixelWidth: 3840, pixelHeight: 2160, refresh: 60) }
            #else
            let m = ShareJoinModel { DeviceDisplay.shareScreen() }
            #endif
            m.name = "Camille"
            if let e { m.demoFailed(code: code, e) } else { m.code = code }
            j.pose(share: m)
        }
        func relay(_ text: String, _ c: AccountRelayModel.Check, _ status: AccessRequest.Status? = nil) {
            j.relay.pose(text, c, status.map { AccessRequest(demo: text, code: "7KD2-M9QX", status: $0) })
        }
        func probe(_ text: String, accounts: Bool, approval: Bool = false) -> AccountRelayModel.Check { .reached(RelayProbe(demo: text, accounts: accounts, approval: approval)) }
        let private_ = "relais.studio-meridien.org"
        func station(_ key: String, setup: Bool = false, away: Bool = false) {
            let s = StationInfo(version: "0.90", updateAvailable: true, updateVersion: "0.91", installable: !setup, requiresSetup: setup)
            store.setDemoStatus(HostStatus(online: true, info: HostInfo(station: s), away: away), for: d.id(key))
        }

        // Ces planches n'ont ni recherche ni second groupe d'ordinateurs à l'accueil.
        if id.hasPrefix("bienvenue.") { Available.searching = false; app.demoLists.keys.forEach(store.forgetDemo); app.demoLists = [:] }
        switch id {
        // Ajouter
        case "ajouter.ordi.a1": j.pose(.list)
        // Jamais dessinés : un ordinateur trouvé, deux, trois.
        case "ajouter.ordi.a1.un", "ajouter.ordi.a1.deux", "ajouter.ordi.a1.trois":
            let names = [salon, fr ? "PC du bureau" : "Office PC", fr ? "PC du grenier" : "Attic PC"].prefix(id.hasSuffix("un") ? 1 : id.hasSuffix("deux") ? 2 : 3)
            FoundComputers.demo = names.map { .init(id: $0, name: $0, candidate: Candidate(name: $0, address: "192.0.2.9", port: 1, expected: nil), fingerprint: nil) }
            j.pose(.list)
        case "ajouter.ordi.a2": j.pose(.compare, name: salon, code: "482 913")
        case "ajouter.ordi.a3": j.pose(.declined, name: salon)
        case "ajouter.ordi.a3.expire": j.pose(.expired, name: salon)
        case "ajouter.ordi.a4": j.pose(.link)
        case "ajouter.ordi.a4.faux": j.link = "kybernow://"; j.pose(.link, error: Ecran.link("start.scan.thisLinkIsntCompleteCopy"))
        case "ajouter.ordi.a5": j.address = "192.168.1.24"; j.pose(.address)
        case "ajouter.ordi.a5.cherche": j.address = "192.168.1.24"; j.pose(.address, busy: true)
        case "ajouter.ordi.a5.rien": j.address = "192.168.1.0"; j.pose(.address, error: Ecran.link("start.address.nothingAnswersAtThisAddress"))
        case "ajouter.ordi.a6": j.pose(.check, name: salon, seen: print)
        case "ajouter.ordi.a7": j.pose(.wrong)
        case "ajouter.ordi.a8": j.pose(.credentials, name: salon)
        case "ajouter.ordi.a9": nobody(); j.pose(.added, name: salon, added: d.id("main"))
        // Rejoindre
        case "ajouter.ordi.j1": share(); j.pose(.join)
        case "ajouter.ordi.j5": share("305 718", .noShare("")); j.pose(.join)
        case "ajouter.ordi.j6": share("305 718", .full("")); j.pose(.join)
        case "ajouter.ordi.j2": share("305 718"); j.pose(.joinWaiting, joinEnds: Date().addingTimeInterval(118.6))
        case "ajouter.ordi.j3": j.pose(.joinDeclined)
        case "ajouter.ordi.j4": j.pose(.joinSilent)
        // Compte
        case "compte.ordi.k1": j.pose(.signingIn)
        case "compte.ordi.k3": j.pose(.connected)
        case "compte.ordi.r1": relay("relais.exemple.org:9443", probe("relais.exemple.org:9443", accounts: true)); j.pose(.relay)
        case "compte.ordi.r2": relay("relais-du-salon.exemple.org", probe("relais-du-salon.exemple.org", accounts: false)); j.pose(.relay)
        case "compte.ordi.r3": relay("ancien-relais.exemple.org", .refused(Ecran.link("start.relay.theRelayIsntAnsweringCheck"))); j.pose(.relay)
        case "compte.ordi.r1.verif": relay("relais.exemple.net", .checking); j.pose(.relay)
        case "compte.ordi.r1.muet": relay("relais-muet.exemple.org", .refused(Ecran.link("start.relay.theRelayIsntAnsweringCheck"))); j.pose(.relay)
        case "compte.ordi.d1": relay(private_, probe(private_, accounts: false, approval: true)); j.pose(.askAccess)
        case "compte.ordi.d2": relay(private_, probe(private_, accounts: false, approval: true), .pending); j.pose(.waitingAccess)
        case "compte.ordi.d3": relay(private_, probe(private_, accounts: true, approval: true), .accepted); j.pose(.accessGranted)
        case "compte.ordi.d4": relay(private_, probe(private_, accounts: false, approval: true), .denied); j.pose(.accessRefused)
        // Bienvenue
        case "bienvenue.ordi.b1", "bienvenue.ordi.b2", "bienvenue.ordi.b3", "bienvenue.ordi.b2.creer":
            nobody()
            app.welcome.show(page: id.hasSuffix("b1") ? .intro : id.hasSuffix("b3") ? .computer : .account)
            if id.hasSuffix("creer") { app.welcome.onNotice?("") }
        case "bienvenue.ordi.v1":
            store.setDemo([])
            nobody()
            FoundComputers.demo = [.init(id: "salon", name: salon, candidate: Candidate(name: salon, address: "192.0.2.9", port: 9443, expected: nil), fingerprint: nil)]
        // Le compte, plus tard
        case "bienvenue.ordi.h": break
        case "bienvenue.ordi.s1": nobody(); app.welcome.demo(card: true)
        case "bienvenue.ordi.s2": nobody(); app.welcome.demo(paired: d.id("main"))
        case "bienvenue.ordi.s3": nobody(); app.welcome.away = store.host(d.id("studio"))
        // Mises à jour
        case "bienvenue.ordi.m1", "bienvenue.ordi.m3":
            station("main"); station("studio")
            if id.hasSuffix("m3") { store.stationConfirm = StationConfirm(hostID: d.id("main"), kind: .update, device: fr ? "iPhone de Camille" : "Camille’s iPhone", home: true) }
        case "bienvenue.ordi.m2": station("main"); station("studio"); store.stationTasks[d.id("main")] = .updating(version: "0.91", since: Date())
        case "bienvenue.ordi.m4": station("main"); station("studio"); store.stationTasks[d.id("main")] = .failed(""); store.stationBannerFollow = [d.id("main")]
        case "bienvenue.ordi.m5": station("main", setup: true); station("studio")
        case "bienvenue.ordi.m6": station("main", away: true); station("studio")
        case "bienvenue.ordi.m7":
            station("main"); station("studio")
            store.stationNotice = StationNotice(lines: ["main", "studio"].map { .init(hostID: d.id($0), name: d.name($0), version: "0.91") }, app: "0.91")
        #if os(macOS)
        case "bienvenue.ordi.m8":
            station("studio")
            UpdateChannels.shared.available = "0.91"
            UpdateChannels.shared.news = ["addingAComputerTakesA", "aFailedConnectionSaysWhy", "theTvConnectsToYour"].map { Ecran.link("start.update.\($0)") }
            app.updateReady = true
        #endif
        default: return false
        }
        return true
    }
}
#endif
