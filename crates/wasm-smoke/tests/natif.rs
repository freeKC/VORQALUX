//! Test natif de la démonstration WebAssembly (MIG-9a, MIG-9d, MIG-9c) : la liste calculée par les exports C
//! (même chemin que le module `.wasm` sous Node, `tools/wasm_smoke.mjs`) est exactement celle
//! d'`attendu.txt` ; chaque valeur d'`attendu.txt` qui vient d'un vecteur figé est relue dans sa
//! source (`docs/spec/fixtures/v1.json`, `crates/fast/tests/vectors/ff1_golden_vectors.txt`). Aucun fichier
//! n'est écrit.

use vq_wasm_smoke::{empreintes, vq_smoke_calculer, vq_smoke_octet};

const ATTENDU: &str = include_str!("../attendu.txt");
const FF1_FIGES: &str = include_str!("../../fast/tests/vectors/ff1_golden_vectors.txt");
const V1: &str = include_str!("../../../docs/spec/fixtures/v1.json");

/// Lignes utiles (ni commentaire ni ligne vide), fins de ligne `\r` retirées.
fn lignes(texte: &str) -> Vec<String> {
    texte
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn valeur<'a>(attendu: &'a [String], nom: &str) -> &'a str {
    let l = attendu
        .iter()
        .find(|l| l.split_once(' ').map(|(n, _)| n) == Some(nom))
        .unwrap_or_else(|| panic!("{nom} absent d'attendu.txt"));
    &l[nom.len() + 1..]
}

/// Valeur chaîne de la première clé `cle` de `docs/spec/fixtures/v1.json` à partir de `apres` (lecture
/// textuelle : le fichier est figé et ses clés sont uniques dans la portée lue).
fn json(cle: &str, apres: &str) -> String {
    let debut = V1.find(apres).expect("portée");
    let i = debut + V1[debut..].find(&format!("\"{cle}\"")).expect("clé");
    let reste = &V1[i + cle.len() + 2..];
    let a = reste.find('"').expect("valeur") + 1;
    let b = a + reste[a..].find('"').expect("fin");
    reste[a..b].to_owned()
}

#[test]
fn exports_rendent_la_liste_attendue() {
    let n = vq_smoke_calculer();
    let octets: Vec<u8> = (0..n)
        .map(|i| u8::try_from(vq_smoke_octet(i)).expect("octet"))
        .collect();
    assert_eq!(vq_smoke_octet(n), u32::MAX, "fin de liste");
    let calcule = String::from_utf8(octets).expect("UTF-8");
    assert_eq!(calcule, empreintes(), "exports et fonction pure");
    assert_eq!(lignes(&calcule), lignes(ATTENDU));
}

#[test]
fn attendus_derives_des_vecteurs_figes() {
    let a = lignes(ATTENDU);
    assert_eq!(
        valeur(&a, "crc32c-123456789"),
        json("crc32c_123456789", "{")
    );
    assert_eq!(valeur(&a, "manifeste-v1-id"), json("manifest_id_hex", "{"));
    assert_eq!(
        valeur(&a, "merkle-trois-chunks-racine"),
        json("root_hex", "\"merkle_three_chunks\"")
    );
    // Réglages FF1 : chaque bloc commence par une ligne `config`.
    let figes = lignes(FF1_FIGES);
    let mut reglage = 0;
    let mut vus = 0;
    for l in &figes {
        let (cle, reste) = l.split_once(' ').expect("ligne `clé valeur`");
        let nom = match cle {
            "config" => {
                reglage += 1;
                continue;
            }
            "banner" => "bandeau",
            "image" => "image",
            "payloads" => "charges",
            _ => continue,
        };
        assert_eq!(
            valeur(&a, &format!("ff1-{reglage}-{nom}")),
            reste,
            "réglage {reglage}"
        );
        vus += 1;
    }
    assert_eq!((reglage, vus), (5, 15), "cinq réglages figés relus");
    let image1 = valeur(&a, "ff1-1-image");
    assert_eq!(valeur(&a, "vq-frame-copie-luma8"), image1);
    // Première réception (MIG-9d) : charges décodées = charges émises du réglage 1 figé.
    assert_eq!(
        valeur(&a, "reception-ff1-1-charges"),
        valeur(&a, "ff1-1-charges")
    );
    let blocs = valeur(&a, "ff1-1-charges").split(' ').count();
    assert_eq!(
        valeur(&a, "reception-ff1-1-etats"),
        format!("1 état(s), {blocs} bloc(s) décodé(s), 0 perdu(s)")
    );
    assert_eq!(valeur(&a, "raptorq-k40-aller-retour"), "ok");
    // Reconstruction en mémoire (MIG-9c ; états produits par vq-sched depuis MIG-9e) : fichier
    // relu depuis le stockage de SHA-256 égal à celui de la source, identique octet pour octet ;
    // le stockage ne garde que le manifeste, le journal et le fichier publié (magasin de symboles
    // supprimé à la finalisation).
    // Deux cas : un chunk plein, reçu sur plusieurs états ; un petit fichier, fini plus tôt (ADR 0022).
    let mut decodes = Vec::new();
    for (cas, taille) in [
        ("reconstruction-memoire", 262_144),
        ("reconstruction-petit", 30_000),
    ] {
        let v = |suffixe: &str| valeur(&a, &format!("{cas}-{suffixe}"));
        assert_eq!(v("sha256"), v("source-sha256"));
        let bilan = v("bilan");
        assert!(bilan.ends_with(&format!(
            "{taille} octets publiés, identique à la source : oui"
        )));
        let mots: Vec<&str> = bilan.split(' ').collect();
        decodes.push(mots[3].parse::<u32>().expect("états décodés"));
        let stockage: Vec<&str> = v("stockage").split(' ').collect();
        assert_eq!(stockage.len(), 3);
        assert!(stockage[0].ends_with("/commits.log:116"));
        assert!(stockage[1].ends_with(&format!("/final/demo-memoire.bin:{taille}")));
        assert!(stockage[2].ends_with("/manifest.bin:256"));
    }
    // 126 symboles par état : K = 1024 demande au moins 9 états.
    assert!(decodes[0] >= 9 && decodes[1] < decodes[0], "{decodes:?}");
    // Toutes les lignes d'attendu.txt ont été contrôlées (3 + 15 + 2 + 1 + 2 + 4 + 4).
    assert_eq!(a.len(), 31);
}
