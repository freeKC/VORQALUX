//! Reconnaissance du contenu livré : fichier, texte ou lien (ADR 0019, `IND-I2-20`).
//!
//! Règle unique du dépôt, appelée par le récepteur **après** la vérification du SHA-256 et la
//! livraison du fichier : [`classify_delivered`] examine le nom assaini et les octets du fichier
//! livré et rend [`Delivered::File`], [`Delivered::Text`] ou [`Delivered::Link`]. Rien ne change
//! dans le transport, le manifeste ni le fichier livré, qui reste écrit comme avant ; la règle
//! n'ouvre rien, ne lit jamais le réseau et ne résout aucun nom. Elle est informative, non
//! normative (ADR 0019, « Travaux ouverts ») ; ses seuils sont ceux proposés par l'ADR.
//!
//! Règle (ADR 0019, « Décision proposée », point 1) :
//!
//! 1. candidat texte : nom terminé par `.txt` (casse ASCII indifférente), fichier d'au plus
//!    [`MAX_TEXT_BYTES`] octets (marque d'ordre des octets comprise), octets UTF-8 valides après
//!    retrait d'une marque d'ordre des octets en tête ; sinon [`Delivered::File`] ;
//! 2. [`Delivered::Link`] si le texte, blancs ASCII de tête et de fin retirés, passe
//!    [`parse_link`] ;
//! 3. sinon [`Delivered::Text`], avec le texte complet (seule la marque d'ordre des octets est
//!    retirée ; les blancs sont gardés : « Copier » copie le texte reçu tel quel).
//!
//! L'affichage d'un texte passe par [`display_text`], qui rend visibles les caractères de
//! contrôle, invisibles et de sens d'écriture ; le texte copié reste [`Delivered::Text`] tel quel.
//!
//! Avant d'ouvrir un lien, l'hôte repasse l'adresse par [`parse_link`] et n'ouvre que
//! l'adresse rendue (jamais une chaîne retouchée par l'interface) : une adresse rendue par
//! cette règle la repasse toujours, à l'identique.
//!
//! L'hôte montré seul est mis en minuscules ASCII par [`display_host`] (`www.exampIe.com`, avec
//! un I majuscule, se lirait `www.example.com`) ; l'adresse, elle, garde la casse reçue.
//!
//! Vecteurs : `crates/rx/tests/contenu_livre/vecteurs.json` (écrits à la main) et `corpus.json`
//! (engendrés, attendus de l'oracle), relus par l'essai `tests/contenu_livre.rs` et par l'oracle
//! Python indépendant du même dossier (lancé par `tools/ci.sh`).

/// Taille maximale du fichier reconnu comme texte (64 Kio, borne d'affichage de l'ADR 0019) ;
/// au-delà, [`Delivered::File`].
pub const MAX_TEXT_BYTES: usize = 64 * 1024;

/// Longueur maximale d'une adresse reconnue comme lien, en octets, après retrait des blancs.
pub const MAX_LINK_BYTES: usize = 2048;

/// Longueur maximale d'un hôte nommé, en octets.
pub const MAX_HOST_BYTES: usize = 253;

/// Longueur maximale d'un libellé d'hôte nommé, en octets.
pub const MAX_LABEL_BYTES: usize = 63;

/// Signe qui remplace, à l'affichage, un caractère de contrôle, invisible ou de sens d'écriture
/// (U+FFFD, caractère de remplacement).
pub const DISPLAY_REPLACEMENT: char = '\u{FFFD}';

/// Nom du schéma du JSON rendu par [`Delivered::to_json`].
pub const DELIVERED_JSON_SCHEMA: &str = "vorqalux-delivered-1";

/// Marque d'ordre des octets UTF-8.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Sens reconnu d'un fichier livré et vérifié.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Delivered {
    /// Fichier ordinaire : le récepteur garde son comportement habituel.
    File,
    /// Petit texte UTF-8 à montrer en lecture seule, avec « Copier » et « Partager ».
    Text {
        /// Texte reçu, marque d'ordre des octets retirée, sans autre retouche : c'est lui qui est
        /// copié ou partagé. À l'écran, montrer [`display_text`] de ce texte.
        text: String,
    },
    /// Une seule adresse `http` ou `https`, à proposer à l'ouverture sur un geste seulement.
    Link(Link),
}

/// Adresse reconnue par [`parse_link`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Link {
    /// Adresse complète, telle qu'elle doit être montrée puis ouverte : celle du texte reçu,
    /// blancs de tête et de fin retirés, schéma ramené en minuscules (`http://` ou `https://`).
    /// ASCII imprimable seulement, au plus [`MAX_LINK_BYTES`] octets.
    pub url: String,
    /// Hôte à montrer seul sur sa ligne : celui de l'adresse, mis en minuscules ASCII par
    /// [`display_host`] (seule retouche ; [`Link::url`] garde la casse reçue). Nom fait de
    /// lettres, chiffres, points et tirets, adresse IPv4 décimale pointée canonique, ou adresse
    /// IPv6 entre crochets (crochets compris). Sans le port.
    pub host: String,
}

impl Delivered {
    /// Forme JSON courte, commune aux liaisons (une ligne, UTF-8) :
    ///
    /// - `{"schema":"vorqalux-delivered-1","kind":"file"}` ;
    /// - `{"schema":…,"kind":"text","text":…,"display":…}` (`display` : [`display_text`]) ;
    /// - `{"schema":…,"kind":"link","url":…,"host":…}`.
    ///
    /// Un lecteur doit tolérer des champs en plus et une valeur de `kind` inconnue (à traiter
    /// comme `file`).
    pub fn to_json(&self) -> String {
        let v = match self {
            Delivered::File => serde_json::json!({
                "schema": DELIVERED_JSON_SCHEMA,
                "kind": "file",
            }),
            Delivered::Text { text } => serde_json::json!({
                "schema": DELIVERED_JSON_SCHEMA,
                "kind": "text",
                "text": text,
                "display": display_text(text),
            }),
            Delivered::Link(link) => serde_json::json!({
                "schema": DELIVERED_JSON_SCHEMA,
                "kind": "link",
                "url": link.url,
                "host": link.host,
            }),
        };
        v.to_string()
    }
}

/// Reconnaît le sens d'un fichier **livré et vérifié** (SHA-256 complet) : fichier, texte ou
/// lien. `name` est le nom assaini que le récepteur a donné au fichier
/// ([`vq_content::sanitize_name`]) ; `bytes` ses octets. Fonction pure : ni réseau, ni
/// résolution de nom, ni horloge, ni fichier ; elle ne panique sur aucune entrée.
pub fn classify_delivered(name: &str, bytes: &[u8]) -> Delivered {
    if !has_txt_extension(name) || bytes.len() > MAX_TEXT_BYTES {
        return Delivered::File;
    }
    let body = bytes.strip_prefix(BOM).unwrap_or(bytes);
    let Ok(text) = std::str::from_utf8(body) else {
        return Delivered::File;
    };
    match parse_link(text) {
        Some(link) => Delivered::Link(link),
        None => Delivered::Text {
            text: text.to_owned(),
        },
    }
}

/// Point 2 de la règle : rend le lien si `text`, blancs ASCII de tête et de fin retirés (espace,
/// tabulation, saut de ligne, saut de page, retour chariot), est une seule adresse `http` ou
/// `https` admise ; sinon `None`. À rappeler juste avant d'ouvrir une adresse, et n'ouvrir que
/// [`Link::url`] rendue.
///
/// Conditions, toutes exigées :
///
/// - au plus [`MAX_LINK_BYTES`] octets, tous ASCII imprimables (ni blanc, ni contrôle, ni
///   caractère hors ASCII : les caractères invisibles et de sens d'écriture sont hors ASCII) ;
/// - schéma `http://` ou `https://`, casse indifférente, liste fermée ;
/// - autorité (jusqu'au premier `/`, `?` ou `#`) sans partie utilisateur (aucun `@`) ;
/// - hôte nommé : libellés non vides de lettres, chiffres et tirets séparés par des points (ni
///   point initial ou final, ni libellé vide), aucun libellé ne commençant ni ne finissant par
///   un tiret, 63 octets au plus par libellé, 253 au plus pour l'hôte ; si son dernier libellé
///   est fait de chiffres ou commence par `0x` (casse indifférente), l'hôte doit être une
///   adresse IPv4 décimale pointée canonique (quatre nombres de 0 à 255, sans zéro de tête ;
///   `0.0.0.0` compris) ; les libellés `xn--` ne sont pas vérifiés (l'hôte est montré sans
///   conversion, en minuscules ASCII) ;
/// - ou adresse IPv6 entre crochets (RFC 4291, IPv4 finale canonique admise, sans identifiant
///   de zone), hors des plages qui cachent une IPv4 : `::ffff:0:0/96` (IPv4 projetée) et `::/96`
///   (IPv4 compatible, `::` compris), quelle que soit l'écriture ; `::1` reste admise ;
/// - port facultatif : 1 à 5 chiffres, de 1 à 65 535 (`:` sans chiffre et port 0 refusés ; zéros
///   de tête admis : `:00080` vaut 80) ;
/// - chemin, requête et fragment selon la grammaire de la RFC 3986 : caractères non réservés,
///   `%` suivi de deux chiffres hexadécimaux, sous-délimiteurs, `:` et `@` ; `/` dans le chemin ;
///   `/` et `?` dans la requête et le fragment ; un seul `#` ; ni `[`, ni `]`, ni `\` hors de
///   l'hôte.
pub fn parse_link(text: &str) -> Option<Link> {
    let s = text.trim_matches(|c: char| c.is_ascii_whitespace());
    let b = s.as_bytes();
    if b.len() > MAX_LINK_BYTES || !b.iter().all(|&c| (0x21..=0x7E).contains(&c)) {
        return None;
    }
    // Tout est ASCII : les découpes par octet tombent sur des frontières de caractère.
    let (scheme, rest) = if starts_with_ignore_case(s, "http://") {
        ("http://", &s[7..])
    } else if starts_with_ignore_case(s, "https://") {
        ("https://", &s[8..])
    } else {
        return None;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    // Défense en profondeur, redondante aujourd'hui (mutant équivalent relevé par la relecture
    // adverse) : un `@` dans l'autorité est déjà refusé plus loin, dans l'hôte nommé (lettres,
    // chiffres, tirets, points), dans l'IPv6 (chiffres hexadécimaux, `:`, IPv4 finale) ou dans le
    // port (chiffres). Gardée pour que la règle ne dépende pas de ces grammaires.
    if authority.contains('@') {
        return None;
    }
    let host = parse_authority(authority)?;
    if !valid_tail(tail) {
        return None;
    }
    Some(Link {
        url: format!("{scheme}{rest}"),
        host: display_host(host),
    })
}

/// Hôte à montrer seul sur sa ligne : lettres ASCII ramenées en minuscules, rien d'autre. Le nom
/// d'hôte et l'IPv6 ne dépendent pas de la casse, et une majuscule peut se lire comme une autre
/// lettre (I majuscule et l minuscule). [`parse_link`] rend déjà [`Link::host`] sous cette forme ;
/// pour comparer un hôte montré à celui que [`parse_link`] vient de rendre, passer l'hôte montré
/// par cette même fonction. Un caractère hors ASCII est laissé tel quel (aucune règle Unicode) ;
/// aucun hôte de lien n'en contient, [`parse_link`] les refuse.
pub fn display_host(host: &str) -> String {
    host.to_ascii_lowercase()
}

/// Texte à montrer à l'écran pour un [`Delivered::Text`] : est remplacé par
/// [`DISPLAY_REPLACEMENT`] chaque caractère de contrôle (catégorie Unicode Cc) autre que le saut
/// de ligne et la tabulation, et chaque caractère de format (catégorie Cf, table
/// [`is_display_hidden`] : marques de sens d'écriture dont U+202E, espaces de largeur nulle,
/// marque d'ordre des octets, caractères d'étiquette U+E0000 à U+E007F…), sauf U+200C, U+200D et
/// U+00AD, gardés parce que des textes ordinaires en ont besoin (émojis composés, persan,
/// césure). Un retour chariot suivi d'un saut de ligne (fin de ligne CRLF) est gardé ; un retour
/// chariot seul est remplacé. Un caractère rendu pour un caractère reçu. Le texte copié ou
/// partagé n'est jamais ce rendu.
pub fn display_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let keep = match c {
            '\n' | '\t' => true,
            '\r' => chars.peek() == Some(&'\n'),
            _ => !(c.is_control() || is_display_hidden(c)),
        };
        out.push(if keep { c } else { DISPLAY_REPLACEMENT });
    }
    out
}

/// Caractères de format gardés tels quels à l'affichage : antiliant sans chasse (U+200C, persan),
/// liant sans chasse (U+200D, émojis composés), trait d'union conditionnel (U+00AD, césure).
/// Limite connue : un U+200C ou U+200D invisible reste dans le texte copié.
pub const DISPLAY_KEPT_FORMAT: [char; 3] = ['\u{00AD}', '\u{200C}', '\u{200D}'];

/// Plages de la catégorie Unicode Cf, épinglées à Unicode 16.0.0 (relevées par `unicodedata` de
/// Python 3.14 ; même table dans l'oracle Python, `CF_PLAGES`, et dans `corpus.json`),
/// plus toute la plage des caractères d'étiquette U+E0000 à U+E007F d'un seul tenant (U+E0000 et
/// U+E0002 à U+E001F ne sont pas attribués : cachés aussi, au cas où une version future les
/// attribuerait). Toute la liste de [`vq_content::is_invisible_format`] y est
/// (essai `display_covers_name_list`).
const FORMAT_RANGES: [(u32, u32); 20] = [
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0000, 0xE007F),
];

/// Caractère de format (catégorie Cf, table [`FORMAT_RANGES`] embarquée, sans dépendance) que
/// [`display_text`] remplace : tous, sauf [`DISPLAY_KEPT_FORMAT`]. Indépendant de
/// [`vq_content::is_invisible_format`], qui sert aux noms de fichiers et ne change pas.
pub fn is_display_hidden(c: char) -> bool {
    if DISPLAY_KEPT_FORMAT.contains(&c) {
        return false;
    }
    let v = u32::from(c);
    FORMAT_RANGES.iter().any(|&(a, b)| (a..=b).contains(&v))
}

/// Nom terminé par `.txt`, casse ASCII indifférente (comparaison par octets : aucune découpe
/// hors frontière de caractère).
fn has_txt_extension(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= 4 && b[b.len() - 4..].eq_ignore_ascii_case(b".txt")
}

fn starts_with_ignore_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// Autorité sans partie utilisateur : rend l'hôte (crochets compris pour IPv6) si l'hôte et le
/// port facultatif sont admis.
fn parse_authority(authority: &str) -> Option<&str> {
    let (host, port) = if authority.starts_with('[') {
        let close = authority.find(']')?;
        let (host, after) = authority.split_at(close + 1);
        let groups = parse_ipv6(&host[1..close])?;
        if hides_ipv4(&groups) {
            return None;
        }
        match after {
            "" => (host, None),
            _ => (host, Some(after.strip_prefix(':')?)),
        }
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        if !valid_reg_host(host) {
            return None;
        }
        (host, port)
    };
    if let Some(p) = port {
        if !valid_port(p) {
            return None;
        }
    }
    Some(host)
}

/// Hôte nommé : au plus 253 octets ; libellés de 1 à 63 octets faits de lettres, chiffres et
/// tirets, sans tiret en tête ni en fin, séparés par des points (donc ni point initial, ni point
/// final, ni libellé vide) ; dernier libellé numérique ou en `0x` : IPv4 décimale pointée
/// canonique exigée.
fn valid_reg_host(host: &str) -> bool {
    if host.is_empty() || host.len() > MAX_HOST_BYTES {
        return false;
    }
    let label_ok = |l: &str| {
        let b = l.as_bytes();
        !b.is_empty()
            && b.len() <= MAX_LABEL_BYTES
            && b.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-')
            && b[0] != b'-'
            && b[b.len() - 1] != b'-'
    };
    if !host.split('.').all(label_ok) {
        return false;
    }
    let last = host.rsplit('.').next().unwrap_or(host);
    let numeric = last.bytes().all(|c| c.is_ascii_digit());
    let hex_prefix = starts_with_ignore_case(last, "0x");
    if numeric || hex_prefix {
        return is_canonical_ipv4(host);
    }
    true
}

/// Quatre nombres décimaux de 0 à 255 séparés par des points, sans zéro de tête.
fn is_canonical_ipv4(s: &str) -> bool {
    let mut parts = 0;
    for part in s.split('.') {
        parts += 1;
        let b = part.as_bytes();
        if b.is_empty()
            || b.len() > 3
            || !b.iter().all(u8::is_ascii_digit)
            || (b.len() > 1 && b[0] == b'0')
        {
            return false;
        }
        let v = b
            .iter()
            .fold(0u32, |acc, &d| acc * 10 + u32::from(d - b'0'));
        if v > 255 {
            return false;
        }
    }
    parts == 4
}

/// Adresse IPv6 en texte (RFC 4291 § 2.2) : huit groupes de 1 à 4 chiffres hexadécimaux, ou
/// moins avec un seul `::` ; une IPv4 canonique finale compte pour deux groupes. Pas
/// d'identifiant de zone. Rend les huit groupes.
fn parse_ipv6(s: &str) -> Option<[u16; 8]> {
    let owned;
    let mut v4 = None;
    let s = if s.contains('.') {
        let colon = s.rfind(':')?;
        let tail = &s[colon + 1..];
        if !is_canonical_ipv4(tail) {
            return None;
        }
        let o: Vec<u16> = tail.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        v4 = Some([(o[0] << 8) | o[1], (o[2] << 8) | o[3]]);
        // L'IPv4 finale vaut deux groupes : lue d'abord comme deux groupes nuls, remplacés à la
        // fin par ses quatre octets.
        owned = format!("{}0:0", &s[..=colon]);
        owned.as_str()
    } else {
        s
    };
    let parse_side = |side: &str| -> Option<Vec<u16>> {
        if side.is_empty() {
            return Some(Vec::new());
        }
        side.split(':')
            .map(|g| {
                if (1..=4).contains(&g.len()) && g.bytes().all(|c| c.is_ascii_hexdigit()) {
                    u16::from_str_radix(g, 16).ok()
                } else {
                    None
                }
            })
            .collect()
    };
    let mut groups: Vec<u16> = match s.split_once("::") {
        Some((left, right)) => {
            if right.contains("::") {
                return None;
            }
            let l = parse_side(left)?;
            let r = parse_side(right)?;
            if l.len() + r.len() > 7 {
                return None;
            }
            let zeros = 8 - l.len() - r.len();
            let mut g = l;
            g.extend(std::iter::repeat_n(0, zeros));
            g.extend(r);
            g
        }
        None => {
            let g = parse_side(s)?;
            if g.len() != 8 {
                return None;
            }
            g
        }
    };
    if let Some([a, b]) = v4 {
        groups[6] = a;
        groups[7] = b;
    }
    groups.try_into().ok()
}

/// Adresse IPv6 qui cache une IPv4 : `::ffff:0:0/96` (IPv4 projetée) ou `::/96` (IPv4
/// compatible, `::` compris), sauf `::1`.
fn hides_ipv4(g: &[u16; 8]) -> bool {
    let mapped = g[..5].iter().all(|&x| x == 0) && g[5] == 0xFFFF;
    let compatible = g[..6].iter().all(|&x| x == 0) && *g != [0, 0, 0, 0, 0, 0, 0, 1];
    mapped || compatible
}

/// Port : 1 à 5 chiffres décimaux, valeur de 1 à 65 535.
fn valid_port(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 5
        && p.bytes().all(|c| c.is_ascii_digit())
        && p.parse::<u32>().is_ok_and(|v| (1..=65_535).contains(&v))
}

/// `pchar` de la RFC 3986, hors encodage `%` (traité à part) : non réservés, sous-délimiteurs,
/// `:` et `@`.
fn is_pchar(c: u8) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'@'
        )
}

/// Chemin (`path-abempty`), requête et fragment de la RFC 3986, à partir du premier `/`, `?` ou
/// `#` qui suit l'autorité.
fn valid_tail(tail: &str) -> bool {
    let (before_fragment, fragment) = match tail.split_once('#') {
        Some((a, f)) => (a, Some(f)),
        None => (tail, None),
    };
    let (path, query) = match before_fragment.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (before_fragment, None),
    };
    valid_component(path, b"/")
        && query.is_none_or(|q| valid_component(q, b"/?"))
        && fragment.is_none_or(|f| valid_component(f, b"/?"))
}

/// Suite de `pchar`, d'encodages `%XX` et des caractères `extra`.
fn valid_component(s: &str, extra: &[u8]) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'%' {
            if i + 2 >= b.len() {
                return false;
            }
            if !(b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit()) {
                return false;
            }
            i += 3;
            continue;
        }
        if !(is_pchar(c) || extra.contains(&c)) {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_forms() {
        for ok in [
            "::",
            "::1",
            "1::",
            "2001:db8::1",
            "1:2:3:4:5:6:7:8",
            "::ffff:192.0.2.1",
            "1:2:3:4:5:6:1.2.3.4",
            "::1.2.3.4",
            "fe80::1:2",
        ] {
            assert!(parse_ipv6(ok).is_some(), "{ok}");
        }
        for bad in [
            "",
            ":",
            ":::",
            "1:2:3:4:5:6:7:8:9",
            "1:2:3:4:5:6:7",
            "1::2::3",
            ":1::2",
            "12345::",
            "fe80::1%25eth0",
            "::ffff:01.2.3.4",
            "1.2.3.4",
            "1:2:3:4:5:6:7:1.2.3.4",
            "g::1",
            "v1.abc",
            "1:::1.2.3.4",
            "1:2:3:4:5:6:7:8::",
            "::1:2:3:4:5:6:7:8",
            "1:2:3:4:5:6:7::1.2.3.4",
            "1:2:3:4:5:6:1.2.3.4::",
        ] {
            assert!(parse_ipv6(bad).is_none(), "{bad}");
        }
        // Sept groupes et `::` (un groupe nul) : admis.
        assert_eq!(
            parse_ipv6("1:2:3:4:5:6:7::"),
            Some([1, 2, 3, 4, 5, 6, 7, 0])
        );
        assert_eq!(parse_ipv6("1:2:3:4::5:6:7"), Some([1, 2, 3, 4, 0, 5, 6, 7]));
        assert_eq!(
            parse_ipv6("::ffff:192.0.2.1"),
            Some([0, 0, 0, 0, 0, 0xFFFF, 0xC000, 0x0201])
        );
        assert_eq!(
            parse_ipv6("1::2:203.0.113.5"),
            Some([1, 0, 0, 0, 0, 2, 0xCB00, 0x7105])
        );
    }

    #[test]
    fn ipv6_hiding_ipv4() {
        for hidden in [
            "::",
            "::ffff:c000:201",
            "::FFFF:192.0.2.1",
            "0:0:0:0:0:ffff:c000:201",
            "::c000:201",
            "::192.0.2.1",
            "::2",
            "::ffff:0:0",
        ] {
            assert!(hides_ipv4(&parse_ipv6(hidden).unwrap()), "{hidden}");
        }
        for shown in [
            "::1",
            "0:0:0:0:0:0:0:1",
            "2001:db8::1",
            "2001::c000:201",
            "2001::ffff:c000:201",
            "2002:c000:201::",
            "2001:db8::ffff:c000:201",
            "::1:0:0:1",
            "64:ff9b::c000:201",
        ] {
            assert!(!hides_ipv4(&parse_ipv6(shown).unwrap()), "{shown}");
        }
    }

    #[test]
    fn display_covers_name_list() {
        // Tout caractère que `sanitize_name` retire des noms est aussi rendu visible, sauf les
        // trois gardés par choix.
        for v in 0..=0x10FFFFu32 {
            let Some(c) = char::from_u32(v) else { continue };
            if vq_content::is_invisible_format(c) && !DISPLAY_KEPT_FORMAT.contains(&c) {
                assert!(is_display_hidden(c), "U+{v:04X}");
            }
        }
        for c in DISPLAY_KEPT_FORMAT {
            assert!(!is_display_hidden(c));
        }
    }

    #[test]
    fn ipv4_canonical() {
        assert!(is_canonical_ipv4("0.0.0.0"));
        assert!(is_canonical_ipv4("255.255.255.255"));
        for bad in [
            "1.2.3",
            "1.2.3.4.5",
            "01.2.3.4",
            "256.0.0.1",
            "1..2.3",
            "1.2.3.",
            "0x7f.0.0.1",
        ] {
            assert!(!is_canonical_ipv4(bad), "{bad}");
        }
    }

    #[test]
    fn percent_at_end_is_refused() {
        assert!(!valid_component("%", b"/"));
        assert!(!valid_component("%4", b"/"));
        assert!(valid_component("%41", b"/"));
    }

    #[test]
    fn json_forms() {
        let f: serde_json::Value = serde_json::from_str(&Delivered::File.to_json()).unwrap();
        assert_eq!(
            f,
            serde_json::json!({"schema": "vorqalux-delivered-1", "kind": "file"})
        );
        let t = classify_delivered("a.txt", "x\u{202E}y".as_bytes());
        let v: serde_json::Value = serde_json::from_str(&t.to_json()).unwrap();
        assert_eq!(v["kind"], "text");
        assert_eq!(v["text"], "x\u{202E}y");
        assert_eq!(v["display"], "x\u{FFFD}y");
        let l = classify_delivered("a.txt", b"https://example.com/");
        let v: serde_json::Value = serde_json::from_str(&l.to_json()).unwrap();
        assert_eq!(v["kind"], "link");
        assert_eq!(v["url"], "https://example.com/");
        assert_eq!(v["host"], "example.com");
        // Hôte montré en minuscules, adresse à l'octet près.
        let l = classify_delivered("a.txt", b"https://www.ExampIe.com/Page");
        let v: serde_json::Value = serde_json::from_str(&l.to_json()).unwrap();
        assert_eq!(v["url"], "https://www.ExampIe.com/Page");
        assert_eq!(v["host"], "www.exampie.com");
    }

    #[test]
    fn display_host_lowers_ascii_only() {
        for (host, shown) in [
            ("www.exampIe.com", "www.exampie.com"),
            ("WWW.EXAMPLE.COM", "www.example.com"),
            ("[2001:DB8::ABCD]", "[2001:db8::abcd]"),
            ("example.com", "example.com"),
            ("192.0.2.1", "192.0.2.1"),
            ("", ""),
            // Hors ASCII : inchangé (É, İ, K du signe kelvin).
            ("CAF\u{C9}.example", "caf\u{C9}.example"),
            ("\u{130}\u{212A}", "\u{130}\u{212A}"),
        ] {
            assert_eq!(display_host(host), shown, "{host}");
            assert_eq!(display_host(shown), shown, "{shown}");
        }
    }
}
