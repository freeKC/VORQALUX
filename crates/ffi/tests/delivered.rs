//! ABI 2.6 : contrat de `nativeClassifyDelivered` (ADR 0019) en Rust pur, sur PC.
//!
//! La liaison n'a pas de règle à elle : ces essais vérifient qu'elle rend le JSON du cœur
//! (`vorqalux_rx::delivered`) pour un nom vide, un contenu vide, un texte, un lien, un fichier
//! ordinaire et un fichier de plus de 64 Kio, qu'elle ne lit que le début du tableau sans changer
//! le résultat, que les déclarations Kotlin et Java du contrat la citent, et que le fichier de
//! réponses relu par les essais JVM de l'application
//! (`apps/android/app/src/test/resources/delivered-fixtures/classify.json`) est bien celui que
//! rend le cœur (variable `VQ_WRITE_DELIVERED_FIXTURE` : le réécrire). Le nom illisible (`null`)
//! passe par la JVM : banc `crates/ffi/jvm/com/vorqalux/receiver/core/DeliveredJniHarness.java`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use vorqalux_rx::delivered::{classify_delivered, DELIVERED_JSON_SCHEMA, MAX_TEXT_BYTES};
use vq_ffi::delivered::{classify_json, BYTES_READ_MAX};

fn json(name: &str, bytes: &[u8]) -> Value {
    serde_json::from_str(&classify_json(name, bytes)).expect("JSON du cœur")
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn reponse_identique_au_coeur() {
    for (name, bytes) in [
        ("note.txt", &b"Bonjour"[..]),
        ("partage.txt", b"https://example.com/"),
        ("photo.jpg", b"https://example.com/"),
        ("", b"texte"),
        ("vide.txt", b""),
    ] {
        assert_eq!(
            classify_json(name, bytes),
            classify_delivered(name, bytes).to_json()
        );
    }
}

#[test]
fn nom_vide_ou_sans_txt_donne_un_fichier() {
    for name in ["", ".txt.", "partage", "partage.txt.pdf", "txt"] {
        let v = json(name, b"https://example.com/");
        assert_eq!(v["schema"], DELIVERED_JSON_SCHEMA, "{name:?}");
        assert_eq!(v["kind"], "file", "{name:?}");
    }
}

#[test]
fn contenu_vide_est_un_texte_vide() {
    let v = json("vide.txt", b"");
    assert_eq!(v["kind"], "text");
    assert_eq!(v["text"], "");
    assert_eq!(v["display"], "");
}

#[test]
fn texte_avec_rendu_d_affichage() {
    let v = json("note.txt", "a\u{202E}b\r\nc\rd\u{200D}é".as_bytes());
    assert_eq!(v["kind"], "text");
    assert_eq!(v["text"], "a\u{202E}b\r\nc\rd\u{200D}é");
    assert_eq!(v["display"], "a\u{FFFD}b\r\nc\u{FFFD}d\u{200D}é");
}

#[test]
fn lien_avec_hote_et_adresse_rendue() {
    let v = json(
        "Titre.TXT",
        b"\xEF\xBB\xBF  HTTPS://example.com:8443/a?b=1#c\n",
    );
    assert_eq!(v["kind"], "link");
    assert_eq!(v["url"], "https://example.com:8443/a?b=1#c");
    assert_eq!(v["host"], "example.com");
    // Adresse refusée par la règle : texte.
    for refuse in [
        &b"javascript:alert(1)"[..],
        b"http://0x7f.1/",
        b"Regarde : https://example.com/",
    ] {
        assert_eq!(json("lien.txt", refuse)["kind"], "text");
    }
}

#[test]
fn octets_invalides_donnent_un_fichier() {
    assert_eq!(json("note.txt", b"\xFF\xFEa")["kind"], "file");
}

#[test]
fn borne_de_64_kio_et_lecture_du_debut_seulement() {
    assert_eq!(BYTES_READ_MAX, MAX_TEXT_BYTES + 1);
    let juste = vec![b'a'; MAX_TEXT_BYTES];
    assert_eq!(json("long.txt", &juste)["kind"], "text");
    let un_de_plus = vec![b'a'; MAX_TEXT_BYTES + 1];
    assert_eq!(json("long.txt", &un_de_plus)["kind"], "file");
    // Plus de 64 Kio : la liaison ne garde que le début, le résultat ne change pas.
    let gros = vec![b'a'; 3 * MAX_TEXT_BYTES];
    assert_eq!(json("long.txt", &gros)["kind"], "file");
    assert_eq!(
        classify_json("long.txt", &gros),
        classify_delivered("long.txt", &gros).to_json()
    );
    // Lien suivi de blancs au-delà de la borne : le fichier entier est trop long, donc fichier.
    let mut lien_long = b"https://example.com/".to_vec();
    lien_long.resize(MAX_TEXT_BYTES + 10, b' ');
    assert_eq!(json("lien.txt", &lien_long)["kind"], "file");
}

/// Nom JNI : déclaré par le contrat Kotlin (référence et copie de l'application, identiques) et
/// par le miroir Java du banc, avec la même forme `(String, ByteArray) -> String`.
#[test]
fn declarations_du_contrat() {
    let r = repo();
    let kt_ref = std::fs::read_to_string(r.join("crates/ffi/kotlin/NativeCore.kt")).unwrap();
    let kt_app = std::fs::read_to_string(
        r.join("apps/android/app/src/main/java/com/vorqalux/receiver/core/NativeCore.kt"),
    )
    .unwrap();
    assert_eq!(
        kt_ref, kt_app,
        "copie de l'application différente de la référence"
    );
    assert!(kt_ref.contains(
        "@JvmStatic external fun nativeClassifyDelivered(name: String, bytes: ByteArray): String"
    ));
    let java = std::fs::read_to_string(
        r.join("crates/ffi/jvm/com/vorqalux/receiver/core/NativeCore.java"),
    )
    .unwrap();
    assert!(java.contains(
        "public static native String nativeClassifyDelivered(String name, byte[] bytes);"
    ));
    let rust = std::fs::read_to_string(r.join("crates/ffi/src/jni_api.rs")).unwrap();
    assert!(rust.contains("fn Java_com_vorqalux_receiver_core_NativeCore_nativeClassifyDelivered<"));
}

/// Cas du fichier de réponses relu par les essais JVM de l'application.
fn cas() -> Vec<(&'static str, &'static str, Vec<u8>)> {
    vec![
        ("fichier", "photo.jpg", b"https://example.com/".to_vec()),
        (
            "texte",
            "partage.txt",
            "Bonjour,\nà demain.\n".as_bytes().to_vec(),
        ),
        (
            "texte_caracteres_caches",
            "note.txt",
            "a\u{202E}b\r\nc\rd\u{1F468}\u{200D}\u{1F4BB}\t\u{E0041}"
                .as_bytes()
                .to_vec(),
        ),
        ("texte_vide", "vide.txt", Vec::new()),
        (
            "texte_adresse_dans_une_phrase",
            "partage.txt",
            b"Regarde : https://example.com/".to_vec(),
        ),
        (
            "texte_schema_refuse",
            "partage.txt",
            b"javascript:alert(1)".to_vec(),
        ),
        (
            "lien",
            "Titre de la page.txt",
            b"\xEF\xBB\xBF  HTTPS://example.com/page?q=1#haut\n".to_vec(),
        ),
        (
            "lien_ipv6_port",
            "lien.txt",
            b"http://[2001:db8::1]:8080/chemin".to_vec(),
        ),
        ("trop_long", "long.txt", vec![b'a'; MAX_TEXT_BYTES + 1]),
        ("octets_invalides", "note.txt", b"\xFF\xFEa".to_vec()),
    ]
}

fn fixture_attendue() -> String {
    let cases: Vec<Value> = cas()
        .into_iter()
        .map(|(label, name, bytes)| {
            serde_json::json!({
                "label": label,
                "name": name,
                "size": bytes.len(),
                "json": classify_json(name, &bytes),
            })
        })
        .collect();
    let doc = serde_json::json!({
        "note": "Réponses de nativeClassifyDelivered (vq-ffi, ABI 2.6) écrites par crates/ffi/tests/delivered.rs ; ne pas modifier à la main (VQ_WRITE_DELIVERED_FIXTURE=1 pour réécrire).",
        "cases": cases,
    });
    ascii_json(&serde_json::to_string_pretty(&doc).unwrap()) + "\n"
}

/// JSON tout en ASCII : chaque caractère hors ASCII (il n'y en a que dans les chaînes) devient
/// `\uXXXX`, par paires de substitution au-delà de U+FFFF ; aucun caractère invisible ou de sens
/// d'écriture n'entre ainsi tel quel dans un fichier suivi.
fn ascii_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut buf = [0_u16; 2];
            for u in c.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

#[test]
fn fichier_de_reponses_des_essais_jvm() {
    let path = repo().join("apps/android/app/src/test/resources/delivered-fixtures/classify.json");
    let attendu = fixture_attendue();
    if std::env::var_os("VQ_WRITE_DELIVERED_FIXTURE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &attendu).unwrap();
    }
    let lu = std::fs::read_to_string(&path).expect("fichier de réponses absent");
    assert_eq!(
        lu, attendu,
        "réponses du cœur changées : relancer avec VQ_WRITE_DELIVERED_FIXTURE=1"
    );
}
