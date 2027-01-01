// Les jeux et les apps à l'accueil du Mac (docs/titres.md) : la liste que
// montrent la rangée et « Tout voir », d'après le magasin commun
// (Cristal/Titles.swift), et le titre choisi, de l'accueil à la session.

import Combine
import KyberKit
import SwiftUI

extension TitleStore {
    func list(_ id: UUID) -> TitleList? {
        guard case .titles? = shelves[id] else { return nil }
        let all = ordered(id)
        guard !all.isEmpty else { return nil }
        let origins = ["steam", "epic", "gog", "ubisoft", "app"].filter { o in all.contains { $0.origin == o } }
        return TitleList(heading: Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"), canLaunch: opens(id), lent: lent(id), resume: resumes(id) ? all.first : nil, titles: all,
                         favorites: opens(id) && !lent(id) ? favorites[id] ?? [] : [], sources: origins.map { .init(key: $0, text: Ecran.link("titles.sources.\($0)")) }, note: note(id))
    }
}

extension AppModel {
    /// Les titres des vrais ordinateurs ; une démonstration sans Station n'en a pas.
    func followTitles() {
        titles.open = { [weak self] t, id in if let self, let h = store.host(id) { open(t, on: h) } }
        titles.starred = { [weak self] t, _, on in self?.show(Ecran.link(on ? "titles.mis" : "titles.enleve", ["t": t.name]), icon: .etoile) }
        titles.refused = { [weak self] in self?.show($0, warning: true) }
        #if DEBUG
        guard !Vitrine.on, !Self.demo || store.trialHost != nil else { return }
        #endif
        titles.console = { [weak self] id in self.flatMap { app in app.store.host(id).flatMap { app.store.console(for: $0) } } }
        store.onAnswer = { [weak titles] in titles?.answered($0, $1) }
        store.onRemoved = { [weak titles] in titles?.forget($0) }
        let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent(AppSpace.folder, isDirectory: true)
        titles.start(store.hosts.map(\.id), directory: folder.appendingPathComponent(Self.demo ? "Titres d'essai" : "Titres", isDirectory: true))
        // Hors de chez soi, un ordinateur répond par son relais.
        titleWatch = store.$status.map { Set($0.filter { $0.value.away && $0.value.online }.keys) }.removeDuplicates().receive(on: DispatchQueue.main).sink { [weak self] away in
            for id in away { if let self, let h = store.host(id), let c = store.console(for: h) { titles.answered(id, c) } }
        }
        // Un titre attend son ordinateur : relu à chaque changement, une fois l'état posé.
        plannedWatch = store.objectWillChange.receive(on: DispatchQueue.main).sink { [weak self] _ in if self?.titles.planned != nil { self?.plannedTitle() } }
    }

    /// Un titre choisi à l'accueil : la session s'ouvre avec lui. Endormi,
    /// l'ordinateur est réveillé et le titre l'attend.
    /// `outside` : choisi hors de la fenêtre (horloge, menu).
    func open(_ title: GameTitle, on host: Host, outside: Bool = false) {
        switch TitleChoice.of(canLaunch: titles.opens(host.id), lent: store.lends[host.id]?.isLent == true, online: store.status[host.id]?.online, canWake: store.canWake(host)) {
        case .nothing: break
        case .open:
            titles.planned = nil
            if outside { connectFromOutside(host, title: title) } else { connect(host, title: title) }
        case let .keep(wake):
            let planned = TitleStore.Planned(host: host.id, title: title)
            titles.planned = planned
            // Une session ne s'ouvre jamais seule longtemps après.
            DispatchQueue.main.asyncAfter(deadline: .now() + TitleChoice.patience) { [weak self] in if self?.titles.planned == planned { self?.titles.planned = nil } }
            if store.waking.contains(host.id) { return }
            if wake { store.wake(host) } else { Task { await store.retry(host) } }
        }
    }

    /// Depuis l'horloge ou son menu : la même règle qu'à l'accueil, sur un état
    /// relu à l'instant. App en arrière-plan, il peut dater d'une demi-minute, et
    /// l'ordinateur avoir été prêté depuis.
    func openFromOutside(_ title: String, on id: UUID) async {
        guard let host = store.host(id) else { return }
        await store.refresh(host)
        guard let t = titles.list(id)?.titles.first(where: { $0.id == title }) else { return }
        open(t, on: host, outside: true)
    }

    /// L'ordinateur attendu répond, ou ne répondra pas.
    private func plannedTitle() {
        guard let p = titles.planned, let host = store.host(p.host) else { return }
        if store.status[p.host]?.online == true {
            titles.planned = nil
            Task {
                // Prêté entre-temps ? Son état ne vient qu'avec la réponse entière.
                await store.refresh(host)
                guard TitleChoice.opensKept(until: p.since.addingTimeInterval(TitleChoice.patience), now: Date(), online: store.status[host.id]?.online == true,
                                            lent: store.lends[host.id]?.isLent == true, busy: !sessions.isEmpty) else { return }
                // Parti ailleurs (réglages, ajout, un autre ordinateur) : le titre ne prend pas l'écran.
                guard route == .home, homePage == .home, journey.page == nil, (selectedID ?? store.ordered.first?.id) == host.id else { return }
                connect(host, title: p.title)
            }
        } else if !store.waking.contains(p.host), store.canWake(host) {
            titles.planned = nil
        }
    }
}
