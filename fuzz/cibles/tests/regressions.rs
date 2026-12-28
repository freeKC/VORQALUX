//! Entrées réduites des défauts trouvés par les cibles : chacune doit passer sans panique. Une
//! entrée fautive trouvée par une campagne s'ajoute ici, réduite, avec la date et la cause.

/// 2026-12-28, `nom_fichier` : la troncature à 128 octets d'un nom long pouvait laisser un nom de
/// périphérique de Windows (« nul »), le contrôle ayant lieu avant elle. Corrigé dans
/// `crates/content/src/name.rs`.
#[test]
fn nom_reserve_apres_troncature() {
    let nom = format!("nul{}x", " ".repeat(125));
    vq_fuzz_cibles::cible_nom_fichier(nom.as_bytes());
    vq_fuzz_cibles::cible_nom_fichier(format!("nul{}x.txt", " ".repeat(130)).as_bytes());
}

/// 2026-12-28, `reprise_session` : une session relue du stockage était reprise même si son fichier
/// dépassait `Limits::max_file_size` (mémoire et `file.part` à la taille annoncée). Corrigé dans
/// `crates/rx/src/receiver.rs`. Ici : 2 Mio annoncés, limite de 1 Mio.
#[test]
fn reprise_au_dela_de_la_taille_admise() {
    vq_fuzz_cibles::cible_reprise_session(&[2, 1, 0, 7, 0, 0, 0, 0, 0, 0x20, 0, 0]);
}

/// 2026-12-28, `fontaine`, première campagne guidée par la couverture : défaut de la CIBLE, pas du
/// produit. Une suite de symboles commencée près de `u32::MAX` dépassait dans la cible elle-même
/// (`(debut..).take(n)`). Corrigé dans `fuzz/cibles/src/transport.rs` ; entrée telle que trouvée.
#[test]
fn fontaine_suite_de_symboles_pres_du_dernier_identifiant() {
    vq_fuzz_cibles::cible_fontaine(&[
        0x02, 0x01, 0x00, 0x00, 0x35, 0x80, 0x09, 0x05, 0x8b, 0x3d, 0x00, 0x01, 0xff, 0xff, 0xff, 0xff,
    ]);
}

/// 2026-12-28, `merkle`, première campagne guidée par la couverture : défaut de la CIBLE, pas du
/// produit. La cible exigeait que toute preuve tirée de l'entrée soit refusée ; le fuzzer a présenté
/// la racine elle-même comme feuille, sans preuve et à l'index 0, ce que la primitive `verify_proof`
/// admet à juste titre (arbre sans étage). Le produit n'y arrive pas : `verify_record` tient la
/// profondeur du manifeste et calcule la feuille à partir des octets. Propriété précisée dans
/// `fuzz/cibles/src/contenu.rs` ; entrée telle que trouvée.
#[test]
fn merkle_racine_presentee_comme_feuille() {
    vq_fuzz_cibles::cible_merkle(&[
        0x04, 0x00, 0x00, 0x00, 0x46, 0x0a, 0xbf, 0x24, 0xea, 0xbb, 0x23, 0x6d, 0x3a, 0x41, 0x11, 0x99,
        0x8f, 0xa0, 0x0a, 0x7b, 0x32, 0xc0, 0x43, 0x80, 0x76, 0x2f, 0x58, 0x14, 0x95, 0x6e, 0xcf, 0x91,
        0xdd, 0xf3, 0x1b, 0x7e,
    ]);
}
