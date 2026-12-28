//! Le texte de Valve (`.vdf`, `.acf`) : clés et valeurs entre guillemets, blocs
//! `{ … }`, commentaires `//`, échappements `\\`, `\"`, `\n`, `\t`. Un fichier
//! mal formé ou trop imbriqué ne donne rien.

use std::collections::BTreeMap;

const MAX_DEPTH: u32 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Text(String),
    Block(Block),
}

/// Les entrées d'un bloc ; les clés se comparent sans la casse, comme Steam.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Block(BTreeMap<String, Node>);

impl Block {
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.0.get(&key.to_ascii_lowercase())
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Node::Text(t) => Some(t),
            Node::Block(_) => None,
        }
    }

    pub fn number(&self, key: &str) -> Option<u64> {
        self.text(key)?.trim().parse().ok()
    }

    pub fn block(&self, key: &str) -> Option<&Block> {
        match self.get(key)? {
            Node::Block(b) => Some(b),
            Node::Text(_) => None,
        }
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.0.values()
    }
}

enum Token {
    Text(String),
    Open,
    Close,
}

struct Tokens<'a>(std::iter::Peekable<std::str::Chars<'a>>);

impl Tokens<'_> {
    /// `Err(())` : guillemet jamais refermé.
    fn next(&mut self) -> Result<Option<Token>, ()> {
        loop {
            let Some(c) = self.0.next() else { return Ok(None) };
            match c {
                '{' => return Ok(Some(Token::Open)),
                '}' => return Ok(Some(Token::Close)),
                '/' if self.0.peek() == Some(&'/') => {
                    for c in self.0.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                '"' => {
                    let mut value = String::new();
                    loop {
                        match self.0.next().ok_or(())? {
                            '"' => return Ok(Some(Token::Text(value))),
                            '\\' => match self.0.next().ok_or(())? {
                                'n' => value.push('\n'),
                                't' => value.push('\t'),
                                other => value.push(other),
                            },
                            other => value.push(other),
                        }
                    }
                }
                c if c.is_whitespace() => {}
                // Un mot sans guillemets, comme dans de vieux fichiers.
                c => {
                    let mut value = String::from(c);
                    while let Some(&n) = self.0.peek() {
                        if n.is_whitespace() || matches!(n, '{' | '}' | '"') {
                            break;
                        }
                        value.push(n);
                        self.0.next();
                    }
                    return Ok(Some(Token::Text(value)));
                }
            }
        }
    }
}

fn block(tokens: &mut Tokens<'_>, depth: u32) -> Option<Block> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut entries = BTreeMap::new();
    loop {
        let key = match tokens.next().ok()? {
            Some(Token::Text(key)) => key,
            Some(Token::Close) if depth > 0 => return Some(Block(entries)),
            None if depth == 0 => return Some(Block(entries)),
            _ => return None,
        };
        let node = match tokens.next().ok()?? {
            Token::Text(value) => Node::Text(value),
            Token::Open => Node::Block(block(tokens, depth + 1)?),
            Token::Close => return None,
        };
        entries.insert(key.to_ascii_lowercase(), node);
    }
}

/// Le premier niveau du fichier ; `None` s'il est mal formé.
pub fn parse(text: &str) -> Option<Block> {
    block(&mut Tokens(text.chars().peekable()), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_fichiers_de_steam() {
        let root = parse(
            r#"
            // écrit par Steam
            "libraryfolders"
            {
                "0" { "path"  "C:\\Program Files (x86)\\Steam"  "apps" { "570" "123" } }
                "1" { "Path" "D:\\Jeux \"Steam\"" }
                contentstatsid 12
            }
            "#,
        )
        .unwrap();
        let folders = root.block("LibraryFolders").unwrap();
        assert_eq!(folders.block("0").unwrap().text("path"), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(folders.block("1").unwrap().text("path"), Some(r#"D:\Jeux "Steam""#));
        assert_eq!((folders.nodes().count(), folders.number("contentstatsid")), (3, Some(12)));
    }

    #[test]
    fn un_fichier_abime_ne_donne_rien() {
        for bad in [r#""AppState" { "appid" "570" "#, r#""AppState" }"#, r#""jamais fermé"#, "{", r#""a" "b" }"#, r#""a""#] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        // Des milliers de blocs imbriqués : refusé, sans épuiser la pile.
        let deep = "\"a\" { ".repeat(200_000);
        assert_eq!(parse(&deep), None);
        assert_eq!(parse(""), Some(Block::default()));
    }
}
