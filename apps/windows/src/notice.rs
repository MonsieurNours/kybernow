//! La notification de fin d'une session (docs/link-ui.md, « Notifications »
//! et « Plusieurs ordinateurs ») : quand elle vient, sans rien de Windows
//! (testé sur le Mac).

/// Ce qu'on sait d'une session qui vient de finir.
#[derive(Debug, Clone, Copy, Default)]
pub struct End {
    /// Fin demandée (« Se déconnecter », fenêtre fermée, Ctrl+Alt+Maj+D).
    pub requested: bool,
    /// L'app se ferme (« Quitter »).
    pub quitting: bool,
    /// Une fenêtre de l'app qu'on voit est au premier plan.
    pub app_in_front: bool,
    /// D'autres sessions continuent (plusieurs ordinateurs).
    pub others_continue: bool,
    /// La session avait montré son image (sinon c'est la connexion qui a
    /// échoué) ; la première session compte toujours (son échec se lit sur
    /// l'accueil, qui peut être caché).
    pub started: bool,
    /// Le message de l'échec reste dans sa fenêtre de connexion, jusqu'à
    /// « Fermer » (session suivante, ou connexion reprise en session).
    pub kept_in_window: bool,
}

/// Une notification pour une fin non demandée dont la fenêtre disparaît : si
/// personne ne regardait (autre app devant), et toujours quand d'autres
/// sessions continuent. Pas quand le message reste affiché dans sa fenêtre.
pub fn end_notification(e: &End) -> bool {
    if e.requested || e.quitting || e.kept_in_window || !e.started {
        return false;
    }
    !e.app_in_front || e.others_continue
}

/// « Le réseau ralentit » (docs/link-ui.md, « La session ») : le débit reste sous les deux tiers de celui voulu trois
/// secondes de suite. Dit une fois toutes les dix minutes au plus.
#[derive(Debug, Default)]
pub struct Slow {
    seconds: u32,
    told: Option<std::time::Instant>,
}

impl Slow {
    /// Une mesure par seconde. `Some` : à dire maintenant, avec le débit voulu et celui d'à présent.
    pub fn second(&mut self, wanted: u32, target: u32, now: std::time::Instant) -> Option<(u32, u32)> {
        self.seconds = if wanted > 0 && target * 3 < wanted * 2 { self.seconds + 1 } else { 0 };
        let long_ago = self.told.is_none_or(|t| now.duration_since(t).as_secs() >= 600);
        (self.seconds >= 3 && long_ago).then(|| {
            self.told = Some(now);
            (wanted, target)
        })
    }

    pub fn is_slow(&self) -> bool {
        self.seconds >= 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_reseau_ralentit() {
        let t = std::time::Instant::now();
        let at = |s| t + std::time::Duration::from_secs(s);
        let mut s = Slow::default();
        assert_eq!(s.second(60, 40, at(0)), None, "deux tiers juste : pas dessous");
        assert_eq!(s.second(60, 30, at(1)), None);
        assert_eq!(s.second(60, 30, at(2)), None);
        assert_eq!(s.second(60, 28, at(3)), Some((60, 28)));
        assert!(s.is_slow());
        assert_eq!(s.second(60, 28, at(4)), None, "dit une fois");
        s.second(60, 60, at(5));
        assert!(!s.is_slow());
        for n in 6..9 {
            assert_eq!(s.second(60, 10, at(n)), None, "moins de dix minutes après");
        }
        assert_eq!(s.second(60, 10, at(603)), Some((60, 10)));
        assert_eq!(s.second(0, 0, at(900)), None, "sans débit voulu");
    }

    fn end() -> End {
        End { started: true, ..Default::default() }
    }

    #[test]
    fn fin_non_demandee() {
        // Une seule session : seulement si personne ne regardait.
        assert!(end_notification(&end()));
        assert!(!end_notification(&End { app_in_front: true, ..end() }));
        // D'autres continuent : toujours, même app au premier plan.
        assert!(end_notification(&End { app_in_front: true, others_continue: true, ..end() }));
    }

    #[test]
    fn pas_de_notification() {
        // « Se déconnecter », « Quitter ».
        assert!(!end_notification(&End { requested: true, others_continue: true, ..end() }));
        assert!(!end_notification(&End { quitting: true, ..end() }));
        // Le message de l'échec reste dans sa fenêtre avec « Fermer » (connexion
        // d'une session suivante, ou connexion reprise en session).
        assert!(!end_notification(&End { kept_in_window: true, others_continue: true, ..end() }));
        assert!(!end_notification(&End { kept_in_window: true, ..end() }));
        // Une session suivante qui n'a jamais montré d'image : sa connexion a échoué.
        assert!(!end_notification(&End { started: false, others_continue: true, ..end() }));
    }
}
