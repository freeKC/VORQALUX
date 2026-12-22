//! Règle de reconnaissance du contenu livré (ADR 0019) confrontée aux vecteurs publiés
//! (`tests/contenu_livre/vecteurs.json`, écrits à la main) et au corpus engendré
//! (`tests/contenu_livre/corpus.json`, 400 cas dont les attendus viennent de l'oracle Python du
//! même dossier : confrontation du Rust à l'oracle), puis essais de propriété sur des entrées
//! pseudo-aléatoires (générateur déterministe, sans dépendance) : aucune panique, tout lien
//! rendu commence par `http://` ou `https://` et repasse la règle à l'identique.
//!
//! Affichage : les caractères à remplacer ne sont pas tirés du code essayé. Ils viennent des
//! plages `hidden` du corpus (table épinglée à Unicode 16.0 de l'oracle Python, confrontée par
//! l'oracle à `unicodedata` quand la version de Python est la même) pour la confrontation sur
//! tous les points de code, et d'une liste écrite dans cet essai pour les cas fixes.
//!
//! Aucune entrée ni sortie hors de la lecture des vecteurs (inclus à la compilation) : essai sans
//! feature.

use serde_json::Value;
use vq_rx::delivered::{
    classify_delivered, display_host, display_text, parse_link, Delivered, MAX_LINK_BYTES,
    MAX_TEXT_BYTES,
};

const VECTEURS: &str = include_str!("contenu_livre/vecteurs.json");
const CORPUS: &str = include_str!("contenu_livre/corpus.json");

/// Octets d'une liste de segments `{"utf8"|"hex", "repeat"?}`.
fn segments(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    for s in v.as_array().expect("liste de segments") {
        let one: Vec<u8> = if let Some(t) = s.get("utf8") {
            t.as_str().expect("utf8").as_bytes().to_vec()
        } else {
            let h = s["hex"].as_str().expect("utf8 ou hex");
            assert!(h.len() % 2 == 0, "hex impair : {h}");
            (0..h.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
                .collect()
        };
        let n = s.get("repeat").map_or(1, |r| r.as_u64().expect("repeat"));
        for _ in 0..n {
            out.extend_from_slice(&one);
        }
    }
    out
}

/// Chaîne donnée directement ou par segments.
fn chaine(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        _ => String::from_utf8(segments(v)).expect("segments UTF-8"),
    }
}

fn vecteurs() -> Value {
    serde_json::from_str(VECTEURS).expect("vecteurs.json lisible")
}

fn corpus() -> Value {
    serde_json::from_str(CORPUS).expect("corpus.json lisible")
}

#[test]
fn classification_suit_les_vecteurs() {
    let v = vecteurs();
    assert_eq!(v["format"], "vorqalux-contenu-livre-vecteurs-1");
    let cas = v["classification"].as_array().expect("classification");
    assert!(cas.len() >= 40, "{} cas, 40 au moins (ADR 0019)", cas.len());
    confronter(cas);
}

#[test]
fn classification_suit_le_corpus_de_l_oracle() {
    let v = corpus();
    assert_eq!(v["format"], "vorqalux-contenu-livre-corpus-1");
    let cas = v["classification"].as_array().expect("classification");
    assert!(cas.len() >= 300, "{} cas", cas.len());
    for kind in ["file", "text", "link"] {
        let n = cas.iter().filter(|c| c["expected"]["kind"] == kind).count();
        assert!(n >= 50, "{n} cas {kind} seulement");
    }
    confronter(cas);
}

fn confronter(cas: &[Value]) {
    let mut ids = std::collections::BTreeSet::new();
    let mut echecs = Vec::new();
    for c in cas {
        let id = c["id"].as_str().expect("id");
        assert!(ids.insert(id.to_owned()), "identifiant en double : {id}");
        let name = c["name"].as_str().expect("name");
        let bytes = segments(&c["content"]);
        let e = &c["expected"];
        let attendu = match e["kind"].as_str().expect("kind") {
            "file" => Delivered::File,
            "text" => Delivered::Text {
                text: chaine(&e["text"]),
            },
            "link" => {
                let url = chaine(&e["url"]);
                let host = chaine(&e["host"]);
                let l = parse_link(&url).unwrap_or_else(|| panic!("{id} : url attendue refusée"));
                assert_eq!(
                    (l.url.as_str(), l.host.as_str()),
                    (url.as_str(), host.as_str())
                );
                Delivered::Link(l)
            }
            k => panic!("{id} : kind inconnu {k}"),
        };
        let obtenu = classify_delivered(name, &bytes);
        if obtenu != attendu {
            echecs.push(format!("{id} : attendu {attendu:?}, obtenu {obtenu:?}"));
        }
        // La forme JSON commune dit le même sens.
        let j: Value = serde_json::from_str(&obtenu.to_json()).expect("JSON");
        assert_eq!(j["schema"], "vorqalux-delivered-1");
        assert_eq!(j["kind"], e["kind"], "{id}");
        if e["kind"] == "link" {
            assert_eq!(j["url"], chaine(&e["url"]), "{id}");
            assert_eq!(j["host"], chaine(&e["host"]), "{id}");
        }
    }
    assert!(echecs.is_empty(), "{}", echecs.join("\n"));
}

#[test]
fn cas_cites_par_l_adr_presents() {
    let v = vecteurs();
    let ids: Vec<&str> = v["classification"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    for id in [
        "lien-seul",
        "lien-entoure-de-blancs",
        "texte-autour-adresse",
        "texte-javascript",
        "lien-schema-majuscules",
        "texte-partie-utilisateur",
        "lien-port",
        "lien-ipv6",
        "texte-sens-ecriture",
        "texte-non-ascii-domaine",
        "lien-2048-octets",
        "texte-2049-octets",
        "fichier-utf8-invalide",
        "lien-marque-ordre-octets",
        "texte-64kio",
        "fichier-64kio-plus-1",
        "fichier-nom-sans-txt",
        "texte-ipv4-entier",
        "texte-ipv4-hexadecimale",
        "texte-ipv4-octale",
        "texte-ipv4-trois-nombres",
        "texte-ipv4-point-final",
        "texte-ipv4-hexadecimale-majuscules",
        "texte-hote-point-final",
        "lien-ipv4-canonique",
        "texte-vide",
        "texte-controle",
        // Relecture adverse : IPv4 cachée dans une IPv6, bornes de groupes, hôte et port.
        "texte-ipv6-ipv4-projetee-hex",
        "texte-ipv6-ipv4-projetee-pointee",
        "texte-ipv6-ipv4-compatible-hex",
        "texte-ipv6-non-specifiee",
        "lien-ipv6-sept-groupes-fin",
        "lien-ipv6-sept-groupes-milieu",
        "texte-ipv6-neuf-groupes-fin",
        "texte-ipv6-neuf-groupes-debut",
        "texte-libelle-vide",
        "texte-point-initial",
        "texte-tiret-initial",
        "texte-tiret-final",
        "texte-libelle-64",
        "texte-hote-254",
        "lien-hote-253",
        "texte-port-zero",
        "texte-port-six-chiffres",
        "lien-xn-non-verifie",
        "lien-ipv4-nulle",
        "lien-port-zeros-de-tete",
        // Arbitrage du pilote : préfixes de traduction gardés comme liens (contrôle N2).
        "lien-ipv6-teredo",
        "lien-ipv6-teredo-ffff",
        "lien-ipv6-6to4",
        "lien-ipv6-nat64",
        "lien-ipv6-ffff-hors-projection",
        // Hôte montré en minuscules ASCII, adresse inchangée (précision 14).
        "lien-hote-majuscule-isolee",
        "lien-hote-majuscules",
        "lien-hote-minuscules",
        "lien-ipv6-majuscules",
        "lien-xn-majuscules",
        "texte-hote-signe-kelvin",
    ] {
        assert!(ids.contains(&id), "cas absent : {id}");
    }
}

#[test]
fn affichage_suit_les_vecteurs() {
    let v = vecteurs();
    let cas = v["display"].as_array().expect("display");
    assert!(!cas.is_empty());
    for c in cas {
        let id = c["id"].as_str().unwrap();
        let entree = chaine(&c["input"]);
        let attendu = chaine(&c["expected"]);
        assert_eq!(display_text(&entree), attendu, "{id}");
    }
}

/// Générateur xorshift64 : déterministe, sans dépendance.
struct Alea(u64);

impl Alea {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Fragments qui mènent souvent aux branches de la règle.
const MORCEAUX: &[&[u8]] = &[
    b"http://",
    b"https://",
    b"HTTP://",
    b"hTtPs://",
    b"example.com",
    b"192.0.2.1",
    b"0x7f",
    b"0X",
    b"0177",
    b"3232235777",
    b"[",
    b"]",
    b"::",
    b"::1",
    b"ffff:",
    b":",
    b":8080",
    b":99999",
    b"@",
    b"/",
    b"?",
    b"#",
    b"%",
    b"%4",
    b"%41",
    b".",
    b"-",
    b"_",
    b"\\",
    b" ",
    b"\t",
    b"\n",
    b"\r",
    b"\x0b",
    b"\x00",
    b"\x7f",
    b"\xef\xbb\xbf",
    b"\xe2\x80\xae",
    b"\xe2\x80\x8b",
    b"\xc3\xa9",
    b"\xff",
    b"\xc3",
    b"a",
    b"Z",
    b"9",
    b"0",
    b"(",
    b"'",
    b"~",
    b"[::ffff:1.2.3.4]",
    b"1.2.3",
];

/// Débuts d'adresse plausibles : la moitié des entrées en partent, pour atteindre souvent `Lien`.
const DEBUTS: &[&[u8]] = &[
    b"https://example.com",
    b"http://198.51.100.1",
    b"HTTP://a-b.example",
    b"https://[::1]",
    b"http://[2001:db8::1]:8080",
    b"https://xn--caf-dma.example:443",
    b"  https://example.org",
    b"https://www.exampIe.com",
    b"http://[2001:DB8::ABCD]",
];

fn entree(a: &mut Alea) -> Vec<u8> {
    let n = a.below(14);
    let mut v = Vec::new();
    if a.below(2) == 0 {
        v.extend_from_slice(DEBUTS[a.below(DEBUTS.len())]);
        // Suite le plus souvent sage (chemin admis), parfois quelconque.
        if a.below(3) != 0 {
            for _ in 0..a.below(4) {
                v.extend_from_slice(
                    [&b"/"[..], b"a", b"?x=1", b"#f", b"%41", b"(", b"~", b"@"][a.below(8)],
                );
            }
            return v;
        }
    }
    for _ in 0..n {
        if a.below(8) == 0 {
            v.push(a.next() as u8);
        } else {
            v.extend_from_slice(MORCEAUX[a.below(MORCEAUX.len())]);
        }
    }
    v
}

fn verifier_lien(url: &str, host: &str) {
    assert!(
        url.starts_with("http://") || url.starts_with("https://"),
        "{url:?}"
    );
    assert!(url.len() <= MAX_LINK_BYTES);
    assert!(url.bytes().all(|c| (0x21..=0x7E).contains(&c)), "{url:?}");
    assert!(
        !host.is_empty() && display_host(url).contains(host),
        "{url:?} {host:?}"
    );
    // Hôte montré : aucune majuscule ASCII, et la mise en minuscules ne le change plus.
    assert!(!host.bytes().any(|c| c.is_ascii_uppercase()), "{host:?}");
    assert_eq!(display_host(host), host);
    // Un lien rendu repasse la règle à l'identique, par les deux portes.
    let again = parse_link(url).unwrap_or_else(|| panic!("lien rendu refusé : {url:?}"));
    assert_eq!((again.url.as_str(), again.host.as_str()), (url, host));
    match classify_delivered("x.txt", url.as_bytes()) {
        Delivered::Link(l) => assert_eq!((l.url.as_str(), l.host.as_str()), (url, host)),
        autre => panic!("lien rendu reclassé {autre:?} : {url:?}"),
    }
}

/// L'adresse rendue pour `text` est celle reçue, à l'octet près : blancs ASCII de bord retirés et
/// schéma en minuscules, rien d'autre (la casse de l'hôte reste celle reçue).
fn verifier_adresse_recue(text: &str, url: &str) {
    let s = text.trim_matches([' ', '\t', '\n', '\r', '\u{C}']);
    let fin = s.find("://").expect("schéma");
    assert_eq!(url, s[..fin].to_ascii_lowercase() + &s[fin..], "{text:?}");
}

/// Caractères à cacher, écrits ici sans reprendre le code essayé : contrôles C0 et C1 et DEL
/// (hors saut de ligne et tabulation ; CR traité à part), et une liste de caractères de format
/// (catégorie Cf) choisie pour couvrir chaque plage de la norme ; à l'inverse, des caractères à
/// garder (dont U+200C, U+200D et U+00AD, gardés par choix, et des voisins des plages).
const A_CACHER: &[char] = &[
    '\u{0}',
    '\u{8}',
    '\u{B}',
    '\u{C}',
    '\u{1B}',
    '\u{1F}',
    '\u{7F}',
    '\u{80}',
    '\u{85}',
    '\u{9F}',
    '\u{600}',
    '\u{605}',
    '\u{61C}',
    '\u{6DD}',
    '\u{70F}',
    '\u{890}',
    '\u{891}',
    '\u{8E2}',
    '\u{180E}',
    '\u{200B}',
    '\u{200E}',
    '\u{200F}',
    '\u{202A}',
    '\u{202E}',
    '\u{2060}',
    '\u{2064}',
    '\u{2066}',
    '\u{2069}',
    '\u{206A}',
    '\u{206F}',
    '\u{FEFF}',
    '\u{FFF9}',
    '\u{FFFB}',
    '\u{110BD}',
    '\u{110CD}',
    '\u{13430}',
    '\u{13438}',
    '\u{13439}',
    '\u{1343F}',
    '\u{1BCA0}',
    '\u{1BCA3}',
    '\u{1D173}',
    '\u{1D17A}',
    '\u{E0000}',
    '\u{E0001}',
    '\u{E0020}',
    '\u{E0041}',
    '\u{E007F}',
];
const A_GARDER: &[char] = &[
    '\n',
    '\t',
    ' ',
    'a',
    '\u{A0}',
    '\u{AD}',
    '\u{200C}',
    '\u{200D}',
    '\u{2028}',
    '\u{2029}',
    '\u{FE0F}',
    '\u{FFFD}',
    '\u{5FF}',
    '\u{606}',
    '\u{200A}',
    '\u{2010}',
    '\u{2065}',
    '\u{2070}',
    '\u{FFF8}',
    '\u{FFFC}',
    '\u{1342F}',
    '\u{13440}',
    '\u{1D172}',
    '\u{1D17B}',
    '\u{E0080}',
    '\u{E0100}',
    '\u{10FFFF}',
    'é',
];

/// Rendu d'un texte quelconque : un caractère pour un caractère ; chaque caractère rendu est le
/// caractère reçu ou le signe de remplacement ; aucun caractère de [`A_CACHER`] ne reste ; un
/// CR ne reste que devant un LF.
fn verifier_affichage(text: &str) {
    let d = display_text(text);
    assert_eq!(d.chars().count(), text.chars().count(), "un pour un");
    let entree: Vec<char> = text.chars().collect();
    for (i, (r, c)) in d.chars().zip(text.chars()).enumerate() {
        assert!(r == c || r == '\u{FFFD}', "{c:?} rendu {r:?}");
        if A_CACHER.contains(&c) {
            assert_eq!(r, '\u{FFFD}', "{c:?} laissé dans {text:?}");
        }
        if c == '\r' {
            let devant_lf = entree.get(i + 1) == Some(&'\n');
            assert_eq!(r == '\r', devant_lf, "CR dans {text:?}");
        }
    }
}

#[test]
fn affichage_cas_fixes_independants() {
    for &c in A_CACHER {
        assert_eq!(
            display_text(&format!("a{c}b")),
            "a\u{FFFD}b",
            "U+{:04X}",
            u32::from(c)
        );
    }
    for &c in A_GARDER {
        let s = format!("a{c}b");
        assert_eq!(display_text(&s), s, "U+{:04X}", u32::from(c));
    }
    assert_eq!(display_text("a\r\nb\rc\r"), "a\r\nb\u{FFFD}c\u{FFFD}");
}

#[test]
fn affichage_tous_les_points_de_code_contre_le_corpus() {
    // Plages de l'oracle (table épinglée, version écrite dans le corpus), pas du code essayé. U+FFFD,
    // signe de remplacement lui-même, est exclu des deux côtés.
    let v = corpus();
    let plages: Vec<(u32, u32)> = v["hidden"]
        .as_array()
        .expect("hidden")
        .iter()
        .map(|p| (p[0].as_u64().unwrap() as u32, p[1].as_u64().unwrap() as u32))
        .collect();
    assert!(plages.len() > 10);
    let mut ecarts = Vec::new();
    for cp in 0..=0x10FFFFu32 {
        let Some(c) = char::from_u32(cp) else {
            continue;
        };
        if c == '\u{FFFD}' {
            continue;
        }
        let attendu = plages.iter().any(|&(a, b)| (a..=b).contains(&cp));
        let rendu = display_text(&c.to_string());
        let cache = rendu == "\u{FFFD}";
        assert!(cache || rendu == c.to_string(), "U+{cp:04X}");
        if cache != attendu {
            ecarts.push(format!("U+{cp:04X}"));
        }
    }
    assert_eq!(v["unicode"], "16.0.0", "version Unicode épinglée du corpus");
    assert!(
        ecarts.is_empty(),
        "écarts avec les plages du corpus : {ecarts:?}"
    );
}

#[test]
fn proprietes_sur_entrees_quelconques() {
    let mut a = Alea(0x9E37_79B9_7F4A_7C15);
    let mut liens = 0usize;
    let mut textes = 0usize;
    let mut majuscules = 0usize;
    for i in 0..200_000 {
        let bytes = entree(&mut a);
        let name = if i % 7 == 0 { "x.bin" } else { "x.txt" };
        match classify_delivered(name, &bytes) {
            Delivered::Link(l) => {
                liens += 1;
                verifier_lien(&l.url, &l.host);
                let brut = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
                verifier_adresse_recue(std::str::from_utf8(brut).unwrap(), &l.url);
                majuscules += usize::from(!l.url.contains(&l.host));
            }
            Delivered::Text { text } => {
                textes += 1;
                assert!(parse_link(&text).is_none());
                verifier_affichage(&text);
            }
            Delivered::File => {
                assert!(
                    name == "x.bin"
                        || std::str::from_utf8(
                            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)
                        )
                        .is_err()
                );
            }
            _ => unreachable!(),
        }
        // `parse_link` seule, sur n'importe quelle chaîne (UTF-8 avec pertes).
        if let Some(l) = parse_link(&String::from_utf8_lossy(&bytes)) {
            verifier_lien(&l.url, &l.host);
        }
    }
    // Le générateur atteint bien les trois issues (sinon l'essai ne prouverait rien).
    assert!(liens > 1000, "{liens} liens seulement");
    assert!(textes > 1000, "{textes} textes seulement");
    assert!(
        majuscules > 100,
        "{majuscules} hôtes reçus avec une majuscule"
    );
}

#[test]
fn bornes_de_taille() {
    let base = b"https://example.com/";
    let mut url = base.to_vec();
    url.resize(MAX_LINK_BYTES, b'a');
    assert!(matches!(
        classify_delivered("a.txt", &url),
        Delivered::Link(_)
    ));
    url.push(b'a');
    assert!(matches!(
        classify_delivered("a.txt", &url),
        Delivered::Text { .. }
    ));
    let big = vec![b'a'; MAX_TEXT_BYTES];
    assert!(matches!(
        classify_delivered("a.txt", &big),
        Delivered::Text { .. }
    ));
    let big = vec![b'a'; MAX_TEXT_BYTES + 1];
    assert_eq!(classify_delivered("a.txt", &big), Delivered::File);
    // Très grand fichier : rendu sans lecture au-delà de la borne.
    let huge = vec![0u8; 8 * MAX_TEXT_BYTES];
    assert_eq!(classify_delivered("a.txt", &huge), Delivered::File);
}

#[test]
fn noms_quelconques_sans_panique() {
    for name in [
        "",
        "t",
        ".txt",
        "é.txt",
        "a.tx",
        "a.TxT",
        "日本.txt",
        "a.txté",
        "ééé",
    ] {
        let _ = classify_delivered(name, b"x");
    }
    assert_eq!(
        classify_delivered(".txt", b"x"),
        Delivered::Text { text: "x".into() }
    );
    assert_eq!(classify_delivered("a.txté", b"x"), Delivered::File);
}
