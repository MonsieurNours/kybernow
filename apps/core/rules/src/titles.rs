//! Les titres d'un ordinateur (docs/titres.md) : ce que « Tout voir », la recherche et la rangée de l'accueil décident,
//! écrit une fois pour le cœur et pour les interfaces qui se compilent sans lui.

/// Les origines, dans l'ordre du filtre. Une origine inconnue est une app.
pub const SOURCES: [&str; 5] = ["steam", "epic", "gog", "ubisoft", "app"];

/// Les origines présentes, pour le filtre de « Tout voir ». Moins de deux : pas de filtre.
pub fn present<'a>(sources: impl Iterator<Item = &'a str> + Clone) -> Vec<&'static str> {
    let l: Vec<&str> = SOURCES.into_iter().filter(|s| sources.clone().any(|x| x == *s)).collect();
    if l.len() < 2 { Vec::new() } else { l }
}

/// Que des apps, aucun jeu : la rangée s'appelle « Apps ». Sans rien, c'est « Jeux et apps ».
pub fn only_apps(mut games: impl Iterator<Item = bool> + Clone) -> bool {
    games.clone().next().is_some() && !games.any(|g| g)
}

/// Un titre répond-il à ce qui est cherché ? Par son nom ou son origine, sans casse ni accents.
pub fn matches(query: &str, name: &str, source: &str) -> bool {
    let q = plain(query.trim());
    q.is_empty() || plain(&format!("{name} {source}")).contains(&q)
}

/// Sans casse ni accents des langues d'Europe.
pub fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(|c| {
            let s: &'static str = match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
                'ç' | 'ć' | 'č' => "c",
                'ď' | 'đ' => "d",
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
                'ğ' => "g",
                'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
                'ł' => "l",
                'ñ' | 'ń' | 'ň' => "n",
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
                'ř' => "r",
                'ś' | 'š' | 'ş' | 'ș' => "s",
                'ť' | 'ț' | 'ţ' => "t",
                'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
                'ý' | 'ÿ' => "y",
                'ź' | 'ż' | 'ž' => "z",
                'œ' => "oe",
                'æ' => "ae",
                'ß' => "ss",
                '’' => "'",
                _ => return vec![c],
            };
            s.chars().collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origines_nom_de_la_rangee_et_recherche() {
        assert_eq!(present(["app", "steam", "steam"].into_iter()), ["steam", "app"]);
        assert!(present(["steam", "steam"].into_iter()).is_empty(), "une seule origine : pas de filtre");
        assert!(only_apps([false, false].into_iter()) && !only_apps([false, true].into_iter()) && !only_apps([].into_iter()));
        assert!(matches(" EPIC ", "Le Potager", "Epic Games") && matches("ecole", "L’École", "Steam") && matches("œuf", "Oeufs", "Apps") && matches("", "x", "y"));
        assert!(!matches("gog", "Le Potager", "Epic Games"));
    }
}
