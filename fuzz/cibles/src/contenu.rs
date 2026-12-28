//! Contenu reçu : nom de fichier, preuves de Merkle, catalogue D1, sens d'un fichier livré.

use vq_content::d1::{catalog_id, parse_catalog, CatalogReader};
use vq_content::{sanitize_name, verify_proof, verify_record, CHUNK_SIZE, MAX_NAME_BYTES};
use vq_rx::delivered::{
    classify_delivered, display_text, is_display_hidden, parse_link, Delivered,
};

use crate::emetteur::{contenu, source};
use crate::lecture::Lecture;

/// Nom de fichier reçu : n'importe quel texte, plus long que ce qu'admet le manifeste compris.
///
/// Propriétés : voir [`verifie_nom`].
pub fn cible_nom_fichier(data: &[u8]) {
    let nom = String::from_utf8_lossy(data);
    verifie_nom(&nom);
}

/// Un nom assaini n'est jamais vide, jamais un chemin, ni un périphérique de Windows ; il tient en
/// 128 octets, et l'assainir de nouveau ne le change plus.
pub fn verifie_nom(nom: &str) {
    let s = sanitize_name(nom);
    assert!(
        !s.is_empty() && s.len() <= MAX_NAME_BYTES,
        "{nom:?} : {s:?}"
    );
    assert!(
        !s.chars()
            .any(|c| c.is_control() || "/\\:<>\"|?*".contains(c)),
        "{nom:?} : {s:?}"
    );
    assert!(!s.starts_with('.') && !s.ends_with('.'), "{nom:?} : {s:?}");
    assert!(s.trim() == s && !s.contains(".."), "{nom:?} : {s:?}");
    let racine = s.split('.').next().unwrap_or("").trim_end_matches(' ');
    let reserve = ["con", "prn", "aux", "nul", "com1", "lpt1"];
    assert!(
        !reserve.iter().any(|r| r.eq_ignore_ascii_case(racine)),
        "{nom:?} : {s:?} désigne un périphérique"
    );
    assert_eq!(sanitize_name(&s), s, "{nom:?} : assainissement instable");
}

/// Record de bloc et preuve de Merkle d'un fichier de deux chunks, altérés.
///
/// Propriétés : le record d'origine est prouvé ; un record, un index, une longueur, une profondeur
/// ou une racine altérés sont refusés ; [`verify_proof`] n'admet que les preuves vraies de
/// l'arbre.
pub fn cible_merkle(data: &[u8]) {
    let mut l = Lecture::new(data);
    let c = contenu(3);
    let m = &c.manifeste;
    let (_, octets) = source(3);
    let index = u32::from(l.u8() & 1);
    let debut = index as usize * CHUNK_SIZE;
    let fin = octets.len().min(debut + CHUNK_SIZE);
    // Record : chunk complété de zéros, puis preuve ; pour deux chunks, la feuille de l'autre.
    let autre = 1 - index as usize;
    let fin_autre = octets.len().min((autre + 1) * CHUNK_SIZE);
    let feuille = |i: usize, o: &[u8]| vq_content::leaf_hash(i as u32, o).expect("feuille");
    let frere = feuille(autre, &octets[autre * CHUNK_SIZE..fin_autre]);
    let mut record = octets[debut..fin].to_vec();
    record.resize(CHUNK_SIZE, 0);
    record.extend_from_slice(&frere);
    let longueur = (fin - debut) as u32;
    let profondeur = m.merkle_depth();
    assert!(verify_record(&record, index, longueur, profondeur, &m.merkle_root).is_ok());

    let mut racine = m.merkle_root;
    let (mut i, mut n, mut d) = (index, longueur, profondeur);
    let change = match l.u8() % 6 {
        0 => l.altere(&mut record, 8) > 0,
        // Preuve seule : 32 derniers octets.
        1 => l.altere(&mut record[CHUNK_SIZE..], 8) > 0,
        2 => {
            i = l.u32();
            i != index
        }
        3 => {
            n = l.u32();
            n != longueur
        }
        4 => {
            d = u32::from(l.u8());
            record.resize(CHUNK_SIZE + 32 * d.min(40) as usize, l.u8());
            d != profondeur
        }
        _ => l.altere(&mut racine, 8) > 0,
    };
    let verdict = verify_record(&record, i, n, d, &racine);
    assert_eq!(
        verdict.is_err(),
        change,
        "verdict faux : {:?}",
        verdict.err()
    );
    if let Ok(donnees) = verdict {
        assert_eq!(donnees, &octets[debut..fin]);
    }

    // Preuve quelconque, de longueur quelconque. Seules les preuves vraies de cet arbre de deux
    // feuilles sont admises : chaque feuille avec sa sœur, et la racine prise pour feuille d'un arbre
    // sans étage (preuve vide, index 0). Ce dernier cas est l'identité de la primitive ; le produit
    // ne l'atteint pas : [`verify_record`] tient la profondeur du manifeste et calcule la feuille à
    // partir des octets (cas 4 plus haut).
    let preuve: Vec<[u8; 32]> = (0..l.parmi(40)).map(|_| l.tableau()).collect();
    let (f, j): ([u8; 32], u32) = (l.tableau(), l.u32());
    let propre = feuille(index as usize, &octets[debut..fin]);
    let vraie = match preuve.as_slice() {
        [] => j == 0 && f == m.merkle_root,
        [s] if j == index => f == propre && *s == frere,
        [s] if j == 1 - index => f == frere && *s == propre,
        _ => false,
    };
    assert_eq!(
        verify_proof(&f, j, &preuve, &m.merkle_root),
        vraie,
        "preuve de {} étage(s) pour l'index {j}",
        preuve.len()
    );
}

/// Catalogue D1 (format de laboratoire).
///
/// Propriétés : l'analyse complète et la lecture en flux s'accordent ; un catalogue accepté se
/// réécrit octet pour octet.
pub fn cible_catalogue_d1(data: &[u8]) {
    const MAX: u64 = 1 << 16;
    let entier = parse_catalog(data, MAX);
    let flux = CatalogReader::new(data, MAX).and_then(CatalogReader::finish);
    match (&entier, &flux) {
        (Ok((c, id)), Ok(v)) => {
            assert_eq!(c.to_bytes(), data);
            assert_eq!((v.header, v.catalog_id), (c.header, *id));
            assert_eq!(catalog_id(data), *id);
        }
        (Err(_), Err(_)) => {}
        _ => panic!("désaccord : {entier:?}, {flux:?}"),
    }
}

/// Sens d'un fichier livré (ADR 0019) : le premier octet donne le nom, le reste est le contenu.
///
/// Propriétés : un lien rendu est ASCII, borné, en `http` ou `https`, sans partie utilisateur, et
/// repasse la règle à l'identique ; un texte affiché n'a plus de caractère caché et garde son
/// nombre de caractères ; le JSON se relit.
pub fn cible_contenu_livre(data: &[u8]) {
    let mut l = Lecture::new(data);
    let nom = match l.u8() % 4 {
        0 => "partage.txt",
        1 => "NOTE.TXT",
        2 => "photo.jpg",
        _ => ".txt",
    };
    let livre = classify_delivered(nom, l.reste());
    let json = livre.to_json();
    let v: serde_json::Value = serde_json::from_str(&json).expect("JSON relu");
    let genre = &v["kind"];
    match &livre {
        Delivered::File => assert_eq!(genre, "file"),
        Delivered::Text { text } => {
            assert_eq!(genre, "text");
            assert_eq!(v["text"], text.as_str());
            assert!(parse_link(text).is_none());
            let vu = display_text(text);
            assert_eq!(vu.chars().count(), text.chars().count());
            assert!(!vu.chars().any(is_display_hidden));
            assert!(!vu
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r')));
        }
        Delivered::Link(lien) => {
            assert_eq!(genre, "link");
            assert_eq!(
                parse_link(&lien.url).as_ref(),
                Some(lien),
                "adresse instable"
            );
            assert!(lien.url.bytes().all(|b| (0x21..=0x7e).contains(&b)));
            assert!(lien.url.len() <= 2048 && lien.host.len() <= 253);
            let reste = lien
                .url
                .strip_prefix("http://")
                .or_else(|| lien.url.strip_prefix("https://"))
                .expect("schéma");
            let autorite = reste.split(['/', '?', '#']).next().unwrap_or("");
            assert!(!autorite.contains('@'));
            assert!(autorite.to_ascii_lowercase().starts_with(&lien.host));
        }
        autre => panic!("variante inconnue : {autre:?}"),
    }
    // La règle du lien seule, sur le texte brut.
    let _ = parse_link(&String::from_utf8_lossy(l.reste()));
}
