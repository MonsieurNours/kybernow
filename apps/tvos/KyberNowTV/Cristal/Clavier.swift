// tvOS n'a pas de raccourcis de clavier : les vues communes gardent les leurs,
// sans effet ici. Le bouton principal a le focus, et Retour annule.

import SwiftUI

enum TVNoShortcut { case defaultAction, cancelAction }

extension View {
    func keyboardShortcut(_: TVNoShortcut?) -> some View { self }
}
