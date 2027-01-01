package fr.leslignesclaires.kybernow.ui.welcome

import fr.leslignesclaires.kybernow.model.Announced
import fr.leslignesclaires.kybernow.ui.account.CodeStep

/*
 * La bienvenue (docs/link-ui.md, « Accueil et compte KyberNow ») : ce que ses trois pages montrent et demandent
 * ([fr.leslignesclaires.kybernow.ui.start.WelcomePages]). Quand la montrer : le cœur (`welcome`).
 */

/** Ce que l'accueil montre. [page] : 0, 1 ou 2. */
data class WelcomeUi(
    val page: Int,
    /** Les ordinateurs vus sur le réseau (ceux de « Sur le réseau » à l'accueil), pour l'écran 3. */
    val announced: List<Announced> = emptyList(),
    /** Le relais de « La page de {relais} s'ouvre… » : `share.kybernow.app`. */
    val relayLabel: String = "share.kybernow.app",
    /** Le lien de l'écran 3 tel qu'on l'écrit : `www.kybernow.app`. */
    val stationLabel: String = "www.kybernow.app",
    /** Au téléviseur, l'écran 2 : la connexion par code (nul ailleurs, ou pas encore demandée). */
    val code: CodeStep? = null,
    /** « Connexion au compte… » : le retour de la page s'échange contre le compte. */
    val signingIn: Boolean = false,
)

/** Ce que l'accueil demande à l'app. */
class WelcomeActions(
    /** « Continuer » (écran 1), « Continuer sans compte » (écran 2). */
    val next: () -> Unit = {},
    /** « Passer » et « Plus tard » : l'accueil est vu, retour à l'accueil de l'app. */
    val skip: () -> Unit = {},
    /** « Connecter un compte » : la connexion de toujours (fenêtre du système ; le code au téléviseur est déjà là). */
    val signIn: () -> Unit = {},
    val cancelSignIn: () -> Unit = {},
    /** « Créer un compte » : la page d'inscription dans le navigateur, puis l'avis. */
    val createAccount: () -> Unit = {},
    /** « Ajouter » un ordinateur vu sur le réseau. */
    val addAnnounced: (Announced) -> Unit = {},
    /** « Rejoindre avec un code ». */
    val join: () -> Unit = {},
    /** Le lien de téléchargement de KyberNow Station. */
    val download: () -> Unit = {},
    /** Au téléviseur : « Nouveau code » après un refus. */
    val newCode: () -> Unit = {},
)
