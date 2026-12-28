//! Assainissement du nom de fichier reçu.
//!
//! Le nom vient du manifeste, donc d'un émetteur non authentifié : il ne doit jamais pouvoir
//! désigner un autre répertoire, un périphérique Windows ou tromper l'utilisateur à
//! l'affichage. Le résultat est un simple nom de fichier, jamais un chemin.

/// Longueur maximale du résultat, en octets UTF-8 (même borne que le champ nom du manifeste).
pub const MAX_NAME_BYTES: usize = 128;

/// Nom utilisé quand il ne reste rien d'exploitable.
pub const DEFAULT_NAME: &str = "vorqalux_received.bin";

/// Extension conservée lors d'une troncature si elle ne dépasse pas cette longueur.
const MAX_KEPT_EXTENSION: usize = 32;

/// Noms de périphériques réservés par Windows, quelle que soit l'extension (`CON.txt` aussi).
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$", "COM0", "COM1", "COM2", "COM3",
    "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "COM¹", "COM²", "COM³", "LPT0", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
];

/// Caractères invisibles de mise en forme (contrôle bidirectionnel, largeur nulle, BOM) :
/// ils permettent de maquiller une extension (`exe.txt` affiché `txt.exe`).
///
/// Liste unique du dépôt : [`sanitize_name`] les retire des noms, et le rendu d'affichage d'un
/// texte livré (`vq_rx::delivered::display_text`, ADR 0019) les remplace par un signe visible.
pub fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

fn is_separator(c: char) -> bool {
    // ':' couvre les lettres de lecteur et les flux alternatifs NTFS (`a.txt:flux`).
    matches!(c, '/' | '\\' | ':')
}

fn is_forbidden(c: char) -> bool {
    matches!(c, '<' | '>' | '"' | '|' | '?' | '*')
}

fn trim_edges(s: &str) -> &str {
    // Windows supprime silencieusement points et espaces finaux ; un point initial masque le
    // fichier sous Unix. On les retire des deux côtés.
    s.trim_matches(|c: char| c == '.' || c.is_whitespace())
}

fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    let stem = stem.trim_end_matches(' ');
    // eq_ignore_ascii_case suffit : seuls les caractères ASCII varient en casse dans la liste,
    // les exposants ¹²³ sont comparés octet à octet.
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem))
}

/// Tronque à `max` octets sur une frontière de caractère.
fn truncate_bytes(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Transforme un nom reçu en nom de fichier sûr.
///
/// - supprime caractères de contrôle et caractères invisibles de mise en forme ;
/// - découpe sur `/`, `\` et `:` ; les composants vides, `.` et `..` disparaissent, les autres
///   sont joints par `_` (`C:\x` → `C_x`, `../../foo` → `foo`) ;
/// - remplace `< > " | ? *` par `_`, réduit toute suite de points à un seul point ;
/// - retire points et espaces en tête et en fin ;
/// - préfixe `_` aux noms de périphériques Windows (`con`, `LPT1.txt`…) ;
/// - borne à [`MAX_NAME_BYTES`] octets en conservant une extension courte ;
/// - remplace un résultat vide par [`DEFAULT_NAME`].
///
/// La normalisation NFC relève du manifeste (vq-wire) et n'est pas refaite ici.
pub fn sanitize_name(name: &str) -> String {
    let mut cleaned = String::with_capacity(name.len().min(4 * MAX_NAME_BYTES));
    for c in name.chars() {
        if c.is_control() || is_invisible_format(c) {
            continue;
        }
        if is_separator(c) {
            cleaned.push('/');
        } else if is_forbidden(c) {
            cleaned.push('_');
        } else {
            cleaned.push(c);
        }
    }

    let mut joined = String::with_capacity(cleaned.len());
    for component in cleaned.split('/') {
        let component = trim_edges(component);
        if component.is_empty() {
            // Couvre aussi `.`, `..` et `...` : réduits à vide par trim_edges.
            continue;
        }
        if !joined.is_empty() {
            joined.push('_');
        }
        joined.push_str(component);
    }

    let mut collapsed = String::with_capacity(joined.len());
    let mut previous_dot = false;
    for c in joined.chars() {
        if c == '.' {
            if previous_dot {
                continue;
            }
            previous_dot = true;
        } else {
            previous_dot = false;
        }
        collapsed.push(c);
    }

    let mut result = trim_edges(&collapsed).to_string();
    if is_reserved(&result) {
        result.insert(0, '_');
    }

    if result.len() > MAX_NAME_BYTES {
        result = match result.rfind('.') {
            Some(dot) if dot > 0 && result.len() - dot <= MAX_KEPT_EXTENSION => {
                let (stem, ext) = result.split_at(dot);
                let stem = truncate_bytes(stem, MAX_NAME_BYTES - ext.len());
                format!("{}{}", trim_edges(stem), ext)
            }
            _ => truncate_bytes(&result, MAX_NAME_BYTES).to_string(),
        };
        result = trim_edges(&result).to_string();
        // La coupe peut laisser un nom réservé que la suite du nom cachait (« nul », des espaces,
        // puis un autre mot) ; il est alors court : le préfixe tient dans la borne.
        if is_reserved(&result) {
            result.insert(0, '_');
        }
    }

    if result.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_detection() {
        assert!(is_reserved("con"));
        assert!(is_reserved("CON.txt"));
        assert!(is_reserved("lpt1"));
        assert!(is_reserved("com¹.log"));
        assert!(is_reserved("nul .tar.gz"));
        assert!(!is_reserved("console"));
        assert!(!is_reserved("com10"));
    }

    #[test]
    fn truncate_respects_char_boundary() {
        assert_eq!(truncate_bytes("ééé", 3), "é");
        assert_eq!(truncate_bytes("abc", 10), "abc");
    }
}
