// Ce que l'app fait autour du premier lancement et des comptes (docs/link-ui.md,
// « Accueil et compte KyberNow »). Les écrans : Cristal/Parcours.swift.

import KyberKit
import SwiftUI

extension AppModel {
    /// « Réessayer » sur un ordinateur appairé : le sondage, puis, s'il ne
    /// répond toujours pas sur ce réseau sans route par le relais, « Hors de
    /// chez vous ? » (sans compte, une fois par jour et par ordinateur).
    func retry(_ host: Host) async {
        await store.retry(host)
        if welcome.offerAway(host, status: store.status[host.id]) {
            route = .home
            showWindow()
        }
    }

    /// Un ordinateur vient d'être appairé : il passe en avant, avec son
    /// bandeau (sans compte, une fois par ordinateur).
    func paired(_ host: Host) {
        welcome.paired(host)
        if welcome.pairedPending == host.id { selectedID = host.id }
    }
}
