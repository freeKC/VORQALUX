//! `analyze-trace` : entonnoir de débits des traces du récepteur (docs/TRACE_FUNNEL.md §6.3).
//!
//! (a) `vorqalux-lab sim` (SIMULATION optique vq-sim) avec `--trace`, `--tx-report`, `--tx-log`,
//!     puis analyse : objet `funnel` aux bonnes lignes, invariants du contrat sur la trace,
//!     bilan `emission` cohérent, `utile_final × durée = taille du fichier`, ordre des débits ;
//! (b) traces matérielles réelles de l'essai 2 (format 0.1.0, sans `funnel`) : faits établis
//!     par `research/reports/M3_physique_essai2.md` (addendum) et `M4_etude_fragments.md` ;
//! (c) entrées corrompues ou hostiles : lignes invalides comptées, aucune panique.

mod common;

use std::io::Write;

use common::{random_file, repo_root, run, run_json, s, temp_dir};
use serde_json::Value;

fn read_jsonl(path: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("ligne JSON"))
        .collect()
}

fn u(v: &Value) -> u64 {
    v.as_u64().unwrap_or_else(|| panic!("entier attendu : {v}"))
}

fn fl(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("nombre attendu : {v}"))
}

/// (a) Simulation optique de bout en bout, 2 chunks, préréglage idéal (recaptures : caméra à
/// 30 i/s, états de B à 10 /s).
#[test]
fn sim_trace_and_tx_report_satisfy_funnel_invariants() {
    let dir = temp_dir("analyze-sim");
    let file = dir.join("f.bin");
    let size = 262_144 + 7_856;
    let sha = random_file(&file, size, 11);
    let trace = dir.join("rx.jsonl");
    let tx = dir.join("tx.json");
    let txlog = dir.join("txlog.jsonl");
    let r = run_json(
        &[
            "sim",
            &s(&file),
            "--store",
            &s(&dir.join("store")),
            "--preset",
            "ideal",
            "--screen",
            "960x540",
            "--resolution",
            "960x540",
            "--trace",
            &s(&trace),
            "--tx-report",
            &s(&tx),
            "--tx-log",
            &s(&txlog),
            "--progress",
            "1",
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS");
    assert_eq!(r["final_file"]["sha256"], sha.as_str());

    // Trace : `funnel` présent dans les lignes progress sans voie et complete/fail, null ailleurs.
    let lines = read_jsonl(&trace);
    for l in &lines {
        let global = (l["event"] == "progress" && l["lane"].is_null())
            || l["event"] == "complete"
            || l["event"] == "fail";
        assert_eq!(!l["funnel"].is_null(), global, "{l}");
        assert_eq!(!l["tiles"].is_null(), l["event"] == "tiles", "{l}");
        assert_eq!(!l["packets"].is_null(), l["event"] == "packets", "{l}");
    }
    // Lignes `packets` (même forme que la trace Android) : une par relevé intermédiaire, plus
    // la fenêtre entamée à la fin ; Σ data = paquets de données remis.
    let pk: Vec<&Value> = lines.iter().filter(|l| l["event"] == "packets").collect();
    assert!(pk.len() >= 2);
    let data_sum: u64 = pk
        .iter()
        .flat_map(|l| l["packets"]["lanes"].as_array().unwrap())
        .map(|v| u(&v["data"]))
        .sum();
    for w in pk.windows(2) {
        assert_eq!(
            w[0]["packets"]["window_end_ns"],
            w[1]["packets"]["window_start_ns"]
        );
    }
    let last = lines.last().unwrap();
    assert_eq!(last["event"], "complete");
    let f = &last["funnel"];
    assert_eq!(u(&f["funnel_version"]), 1);
    // Invariants du contrat (V1 seul, CLI : tous les paquets valides sont remis).
    let accepted = u(&f["packets_accepted"]);
    let manifest = u(&f["packets_manifest"]);
    let data = u(&f["packets_data"]);
    assert_eq!(data_sum, data, "Σ data des lignes packets = packets_data");
    assert_eq!(
        accepted,
        u(&f["packets_ignored_paused"]) + u(&f["packets_idle"]) + manifest + data,
        "I1"
    );
    let routed = u(&f["fragments_new"])
        + u(&f["fragments_duplicate"])
        + u(&f["fragment_conflicts"])
        + u(&f["fragments_for_verified_chunks"]);
    assert_eq!(manifest + data, routed, "I2");
    assert!(
        u(&f["symbols_new"]) <= u(&f["symbols_completed"]) + u(&f["prebuffer_drained"]),
        "I4"
    );
    assert_eq!(u(&f["decode_successes"]), u(&f["chunks_committed"]), "I5");
    let valid = u(&f["phy_packets_valid"]);
    assert_eq!(
        valid - u(&f["phy_packets_dropped"]),
        accepted + u(&f["packets_invalid"]),
        "I6"
    );
    assert_eq!(
        valid,
        u(&f["phy_rs_attempts"]) - u(&f["phy_rs_failures"]),
        "I7"
    );
    assert_eq!(u(&f["bytes_verified"]), size, "I9");
    assert_eq!(u(&f["bytes_verified_optical"]), size);
    assert_eq!(u(&f["bytes_verified_resumed"]), 0);
    // I10 : monotonie des compteurs d'une ligne à la suivante.
    let funnels: Vec<&Value> = lines
        .iter()
        .filter(|l| !l["funnel"].is_null())
        .map(|l| &l["funnel"])
        .collect();
    for w in funnels.windows(2) {
        for k in [
            "phy_packets_valid",
            "packets_accepted",
            "fragments_new",
            "symbols_new",
        ] {
            assert!(u(&w[1][k]) >= u(&w[0][k]), "I10 {k}");
        }
    }

    // Bilan d'émission : partitions du contrat §6.2.
    let e: Value = serde_json::from_str(&std::fs::read_to_string(&tx).unwrap()).unwrap();
    let e = &e["emission"];
    assert_eq!(u(&e["emission_version"]), 1);
    assert_eq!(e["source"], "simulation");
    let t = &e["totals"];
    assert_eq!(u(&t["packets"]), u(&t["states_displayed"]) * 18);
    assert_eq!(
        u(&t["packets"]),
        u(&t["packets_manifest"]) + u(&t["packets_data"]) + u(&t["packets_idle"])
    );
    assert_eq!(
        u(&t["packets_data"]),
        u(&t["fragments_source"]) + u(&t["fragments_repair"])
    );
    assert_eq!(u(&t["codeword_bytes"]), u(&t["packets"]) * 96);
    let lanes_sum: u64 = e["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| u(&l["packets"]))
        .sum();
    assert_eq!(lanes_sum, u(&t["packets"]));
    // Journal par présentation : une ligne present par présentation, mêmes paquets.
    let log = read_jsonl(&txlog);
    let presents: Vec<&Value> = log.iter().filter(|l| l["event"] == "present").collect();
    assert_eq!(presents.len() as u64, u(&e["presentations"]));
    let shown: u64 = presents
        .iter()
        .flat_map(|p| p["states"].as_array().unwrap())
        .map(|st| u(&st["packets"]))
        .sum();
    assert_eq!(shown, u(&t["packets"]));
    assert_eq!(log.last().unwrap()["event"], "end");

    // Analyse.
    let a = run_json(
        &[
            "analyze-trace",
            &s(&trace),
            "--tx",
            &s(&tx),
            "--txlog",
            &s(&txlog),
            "--window",
            "5",
            "--csv",
            &s(&dir.join("w.csv")),
            "--json",
        ],
        0,
    );
    assert_eq!(a["source"], "simulation");
    assert!(a["nature"].as_str().unwrap().contains("SIMULATION"));
    assert_eq!(a["segments"][0]["base"], "funnel");
    assert_eq!(a["segments"][0]["horloge"], "sim");
    assert_eq!(a["segments"][0]["statut"], "PASS");
    let g = &a["global"];
    let seconds = fl(&g["seconds"]);
    assert!(seconds > 0.0);
    // utile_final × durée = taille du fichier (toute la fenêtre de réception, aucun octet repris).
    let utile = fl(&g["utile_final_octet_s"]);
    assert!(
        (utile * seconds - size as f64).abs() < 1e-6 * size as f64,
        "{utile} × {seconds} ≠ {size}"
    );
    // nouveaux ≤ corrigé ≤ brut reçu : toujours vrai (fragments ⊂ paquets remis, 32 < 60 < 96).
    let nouveaux = fl(&g["nouveaux_octet_s"]);
    let corrige = fl(&g["corrige_octet_s"]);
    let brut_recu = fl(&g["brut_recu_correct_octet_s"]);
    assert!(
        nouveaux <= corrige && corrige <= brut_recu,
        "{nouveaux} {corrige} {brut_recu}"
    );
    assert!(utile <= nouveaux);
    // brut reçu ≤ brut affiché : FAUX avec recaptures (B photographiée ~3 fois par état).
    let affiche = fl(&a["emission"]["brut_affiche_octet_s"]);
    assert!(
        brut_recu > affiche,
        "recaptures attendues : {brut_recu} ≤ {affiche}"
    );
    let rb = &a["reception_par_paquet_emis"]["voies"][0];
    assert_eq!(rb["voie"], "B");
    assert!(fl(&rb["captures_par_paquet_affiche"]) > 1.0);
    // Ce qui reste vrai au niveau des paquets distincts : fragments nouveaux ≤ paquets utiles
    // affichés (sans éviction d'assemblage).
    let ratio =
        fl(&a["reception_par_paquet_emis"]["fragments_nouveaux_sur_paquets_utiles_affiches"]);
    assert!(ratio > 0.0 && ratio <= 1.0, "{ratio}");
    // Rendements tous connus en simulation optique.
    for k in [
        "rendement_verrouillage",
        "rendement_rs",
        "rendement_remise",
        "rendement_nouveaute",
        "rendement_symboles",
        "rendement_decodage",
        "rendement_utile",
        "rendement_global",
    ] {
        let v = fl(&g[k]);
        assert!((0.0..=1.0).contains(&v), "{k} = {v}");
    }
    assert!((fl(&g["rendement_remise"]) - 1.0).abs() < 1e-12);
    // Kio/s cohérents.
    assert!((fl(&a["global_kio_s"]["utile_final_kio_s"]) * 1024.0 - utile).abs() < 1e-6);
    // Recalage exact en simulation, débit affiché par fenêtre depuis le journal.
    let rp = &a["rapprochement"];
    assert_eq!(rp["method"], "simulation");
    assert_eq!(fl(&rp["uncertainty_s"]), 0.0);
    assert!(fl(&rp["brut_recu_correct_sur_affiche"]) > 1.0);
    assert_eq!(rp["affiche_suppose_stationnaire"], false);
    let windows = a["fenetres"].as_array().unwrap();
    assert!(!windows.is_empty());
    assert!(windows
        .iter()
        .any(|w| w["brut_affiche_octet_s"].is_number()));
    // Fin de transfert : 2 chunks, états, tuiles (grille 6 × 3).
    assert_eq!(u(&a["attente_finale"]["chunks_total"]), 2);
    assert_eq!(a["attente_finale"]["transfert_complet"], true);
    assert_eq!(a["tuiles"]["rangees"].as_array().unwrap().len(), 3);
    assert_eq!(a["tuiles"]["tuiles"].as_array().unwrap().len(), 18);
    assert!(fl(&a["etats"]["part_accroche"]) > 0.9);
    assert_eq!(a["correlation_journal"]["instants_de_manque"], 0);
    assert_eq!(a["pertes_par_voie"]["voies"].as_array().unwrap().len(), 4);
    // Les lignes par voie couvrent toute la fenêtre des relevés : Σ voies = phy_packets_valid.
    let lanes_valid: u64 = a["pertes_par_voie"]["voies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| u(&v["captures_valides"]))
        .sum();
    assert_eq!(lanes_valid, u(&a["global_comptes"]["packets_valid"]));
    assert_eq!(lanes_valid, valid);
    // Perte par paquet émis (canal idéal) : encadrement contenant une perte quasi nulle,
    // recaptures de B (≈ 3 captures par paquet distinct).
    let pl = &a["perte_par_paquet_emis"];
    assert_eq!(pl["methode"], "journal", "{pl}");
    assert!(u(&pl["fenetres_retenues"]) > 0);
    for v in pl["voies"].as_array().unwrap() {
        let (lo, hi) = (fl(&v["taux_perte_min"]), fl(&v["taux_perte_max"]));
        assert!(lo <= 0.001 && hi < 0.02, "{v}");
    }
    let cap = fl(&pl["voies"][0]["captures_par_paquet_distinct"]);
    assert!((2.5..3.5).contains(&cap), "{cap}");
    // CSV : en-tête + une ligne par fenêtre.
    let csv = std::fs::read_to_string(dir.join("w.csv")).unwrap();
    assert_eq!(csv.lines().count(), windows.len() + 1);
    assert!(csv.starts_with("segment,t_debut_s,t_fin_s,seconds,base,brut_affiche_octet_s"));

    // Texte : la nature est annoncée.
    let out = run(&["analyze-trace", &s(&trace), "--tx", &s(&tx)]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("[SIMULATION]"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// (b) Traces matérielles de l'essai 2 (format 0.1.0, sans `funnel`) : repli documenté sur les
/// champs historiques, faits établis par les rapports d'essai.
#[test]
fn real_trial2_traces_reproduce_established_facts() {
    let data = repo_root().join("apps/cli/tests/fixtures/m3_essai2");
    let t1 = data.join("m3_essai2_trace_avant_arret.jsonl");
    let t2 = data.join("m3_essai2_trace_apres_reprise.jsonl");
    let tx = data.join("m3_essai2_tx.json");
    let a = run_json(
        &[
            "analyze-trace",
            &s(&t1),
            &s(&t2),
            "--tx",
            &s(&tx),
            "--rx-offset-s",
            "0",
            "--rx-offset-s",
            "101.4",
            "--json",
        ],
        0,
    );
    assert_eq!(a["source"], "materiel");
    let segs = a["segments"].as_array().unwrap();
    assert_eq!(segs.len(), 2);
    for sg in segs {
        assert_eq!(sg["base"], "historique");
        assert_eq!(sg["placement"], "declare");
    }
    assert_eq!(segs[1]["statut"], "PASS");
    assert_eq!(u(&segs[1]["chunks_verifies_fin"]), 16);
    assert_eq!(u(&segs[0]["time_to_lock_ms"]), 4354);
    for e in a["entrees"].as_array().unwrap() {
        assert_eq!(u(&e["lignes_invalides"]), 0);
        assert_eq!(u(&e["releves_avec_entonnoir"]), 0);
    }
    // 16 chunks, tous prouvés depuis l'optique (7 avant l'arrêt, 9 après la reprise).
    let w = &a["attente_finale"];
    assert_eq!(u(&w["chunks_total"]), 16);
    assert_eq!(w["transfert_complet"], true);
    assert_eq!(u(&a["global_comptes"]["optical_bytes"]), 4_194_304);
    // Attente finale de l'ordre de 100 s (M4 : 15/16 à 260,9 s, 16/16 à 363,8 s).
    let wait = fl(&w["attente_s"]);
    assert!((95.0..=110.0).contains(&wait), "attente {wait}");
    assert!((fl(&w["t_avant_dernier_s"]) - 260.9).abs() < 0.5);
    assert!((fl(&w["t_dernier_s"]) - 363.4).abs() < 1.0);
    // Longue période sans symbole nouveau alors que des paquets valides arrivent, chunk 15/16.
    let st = &a["sans_symbole_nouveau"];
    assert!(fl(&st["plus_longue_s"]) >= 60.0);
    let longest = st["periodes"]
        .as_array()
        .unwrap()
        .iter()
        .max_by(|x, y| fl(&x["duree_s"]).total_cmp(&fl(&y["duree_s"])))
        .unwrap();
    assert_eq!(u(&longest["chunks_verifies_debut"]), 15);
    assert_eq!(u(&longest["chunks_verifies_fin"]), 15);
    assert!(fl(&longest["paquets_valides_par_s"]) > 1000.0);
    // Base historique : étages non mesurés à null, jamais 0.
    let g = &a["global"];
    for k in [
        "nouveaux_octet_s",
        "doublons_octet_s",
        "rendement_verrouillage",
        "rendement_nouveaute",
        "rendement_decodage",
    ] {
        assert!(g[k].is_null(), "{k} devrait être null");
    }
    assert!(fl(&g["brut_recu_correct_octet_s"]) > 0.0);
    assert!(fl(&g["rendement_rs"]) > 0.5 && fl(&g["rendement_rs"]) < 1.0);
    // Débit moyen jusqu'au dernier chunk ≈ 11,3 Kio/s (addendum : 4 096 Kio / 363 s).
    let kio = fl(&a["bout_en_bout"]["utile_jusqu_au_dernier_chunk_kio_s"]);
    assert!((kio - 11.3).abs() < 0.2, "{kio}");
    // Bilan historique de l'émetteur, sans recalage possible : rapports non alignés seulement.
    assert_eq!(a["emission"]["format"], "bilan_historique");
    assert_eq!(a["rapprochement"]["method"], "aucun");
    assert!(a["rapprochement"]["brut_recu_correct_sur_affiche"].is_null());
    assert!(a["rapprochement"]["non_aligne_brut_recu_correct_sur_affiche"].is_number());
    // Sans --rx-offset-s : enchaînement sans écart, signalé.
    let b = run_json(&["analyze-trace", &s(&t1), &s(&t2), "--json"], 0);
    assert_eq!(b["segments"][1]["placement"], "enchaine_sans_ecart");
    assert_eq!(b["bout_en_bout"]["ecarts_connus"], false);
    assert!(b["avertissements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w.as_str().unwrap().contains("enchaînées")));
    let wait_b = fl(&b["attente_finale"]["attente_s"]);
    assert!((wait_b - wait).abs() < 1e-9, "même trace : même attente");
}

/// (c) Entrées corrompues : comptées et ignorées, jamais de panique.
#[test]
fn corrupted_inputs_are_counted_not_fatal() {
    let dir = temp_dir("analyze-hostile");
    let trace = dir.join("hostile.jsonl");
    {
        let mut w = std::fs::File::create(&trace).unwrap();
        let ok = |ns: u64, valid: u64, uniq: u64, verified: u64| {
            format!(
                "{{\"run_id\":\"r1\",\"monotonic_ns\":{ns},\"source\":\"materiel\",\"event\":\"progress\",\"lane\":null,\"packets_valid\":{valid},\"unique_symbols\":{uniq},\"verified_bytes\":{verified},\"rs_failures\":0}}\n"
            )
        };
        w.write_all(ok(1_000_000_000, 10, 1, 0).as_bytes()).unwrap();
        w.write_all(b"pas du JSON\n").unwrap();
        w.write_all(b"{\"event\":\"progress\",\"monotonic_ns\":\"texte\"}\n")
            .unwrap();
        w.write_all(b"{\"run_id\":\"r1\",\"event\":\"progress\",\"monotonic_ns\":-5}\n")
            .unwrap();
        w.write_all(b"{\"run_id\":\"r1\",\"event\":\"inconnu\",\"monotonic_ns\":5}\n")
            .unwrap();
        w.write_all(
            b"{\"run_id\":\"r1\",\"event\":\"progress\",\"lane\":\"Z\",\"monotonic_ns\":5}\n",
        )
        .unwrap();
        w.write_all(&[0xff, 0xfe, 0x00, b'\n']).unwrap();
        w.write_all(b"{\"tronque\": [1, 2,\n").unwrap();
        w.write_all(b"\n").unwrap();
        // Ligne de 2 Mio (au-delà de la borne de 1 Mio).
        let mut long = vec![b'x'; 2 << 20];
        long.push(b'\n');
        w.write_all(&long).unwrap();
        // Relevé qui recule dans le temps : ignoré.
        w.write_all(ok(500_000_000, 11, 1, 0).as_bytes()).unwrap();
        // Entonnoir hostile : compteurs gigantesques puis qui reculent.
        w.write_all(
            format!(
                "{{\"run_id\":\"r1\",\"monotonic_ns\":2000000000,\"source\":\"materiel\",\"event\":\"progress\",\"lane\":null,\"packets_valid\":{m},\"unique_symbols\":{m},\"verified_bytes\":{m},\"rs_failures\":{m},\"funnel\":{{\"funnel_version\":1,\"phy_packets_valid\":{m},\"fragments_new\":{m},\"bytes_verified\":{m},\"sessions_created\":{m}}}}}\n",
                m = u64::MAX
            )
            .as_bytes(),
        )
        .unwrap();
        w.write_all(b"{\"run_id\":\"r1\",\"monotonic_ns\":3000000000,\"source\":\"materiel\",\"event\":\"progress\",\"lane\":null,\"packets_valid\":3,\"funnel\":{\"funnel_version\":1,\"phy_packets_valid\":3,\"fragments_new\":1}}\n").unwrap();
        // Voies et tuiles hostiles.
        for ns in [1_000_000_000u64, 2_000_000_000, 3_000_000_000] {
            w.write_all(
                format!(
                    "{{\"run_id\":\"r1\",\"monotonic_ns\":{ns},\"event\":\"progress\",\"lane\":\"B\",\"packets_valid\":{},\"rs_failures\":{}}}\n",
                    u64::MAX - 3 + ns / 1_000_000_000,
                    u64::MAX
                )
                .as_bytes(),
            )
            .unwrap();
        }
        w.write_all(b"{\"run_id\":\"r1\",\"monotonic_ns\":3000000000,\"event\":\"tiles\",\"tiles\":[{\"tile\":999,\"valid\":[1,1,1,1]},{\"tile\":2,\"valid\":[1,0,0,0],\"rs_fail\":[18446744073709551615,0,0,0]}]}\n").unwrap();
        w.write_all(b"{\"run_id\":\"r1\",\"monotonic_ns\":3000000000,\"event\":\"tiles\",\"tiles\":[{\"tile\":1,\"valid\":[1,2]}]}\n").unwrap();
        w.write_all(ok(4_000_000_000, 40, 3, 0).as_bytes()).unwrap();
    }
    let a = run_json(&["analyze-trace", &s(&trace), "--json"], 0);
    let e = &a["entrees"][0];
    assert_eq!(u(&e["lignes_trop_longues"]), 1);
    assert!(u(&e["lignes_invalides"]) >= 5, "{e}");
    assert_eq!(u(&e["evenements_inconnus"]), 2);
    assert_eq!(u(&e["lignes_vides"]), 1);
    assert_eq!(u(&e["releves_ignores_horodatage"]), 1);
    assert_eq!(u(&e["releves"]), 5);
    // Compteurs qui reculent : débits inconnus, jamais négatifs ni inventés.
    for p in a["series"].as_array().unwrap() {
        for (k, v) in p.as_object().unwrap() {
            if let Some(x) = v.as_f64() {
                assert!(x.is_finite() && (x >= 0.0 || k == "t_debut_s"), "{k} = {x}");
            }
        }
    }
    assert!(!a["avertissements"].as_array().unwrap().is_empty());
    // Le texte passe aussi.
    assert!(run(&["analyze-trace", &s(&trace)]).status.success());

    // Fichier sans aucun relevé exploitable : erreur claire (code 1), pas de panique.
    let empty = dir.join("vide.jsonl");
    std::fs::write(&empty, b"\n\n{]\n").unwrap();
    let out = run(&["analyze-trace", &s(&empty)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("aucune trace exploitable"));
    // Fichier absent.
    let out = run(&["analyze-trace", &s(&dir.join("absent.jsonl"))]);
    assert_eq!(out.status.code(), Some(1));
    // Bilan émetteur illisible ou non reconnu : argument invalide (64).
    let bad_tx = dir.join("tx.json");
    std::fs::write(&bad_tx, b"{\"rien\": 1}").unwrap();
    let out = run(&["analyze-trace", &s(&trace), "--tx", &s(&bad_tx)]);
    assert_eq!(out.status.code(), Some(64));
    std::fs::write(&bad_tx, b"\x00\x01binaire").unwrap();
    let out = run(&["analyze-trace", &s(&trace), "--tx", &s(&bad_tx)]);
    assert_eq!(out.status.code(), Some(64));
    // Journal émetteur corrompu : lignes comptées, analyse faite.
    let bad_log = dir.join("txlog.jsonl");
    std::fs::write(
        &bad_log,
        b"garbage\n{\"event\":\"present\",\"t_ns\":\"x\"}\n{\"event\":\"present\",\"t_ns\":5,\"missed_refreshes\":2,\"states\":[{\"lane\":\"Q\",\"packets\":18446744073709551615}]}\n{\"event\":\"present\",\"t_ns\":1}\n{\"event\":\"autre\"}\n",
    )
    .unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&trace),
            "--txlog",
            &s(&bad_log),
            "--offset-s",
            "-1.5",
            "--json",
        ],
        0,
    );
    let j = &a["emission"]["journal"];
    assert_eq!(u(&j["lignes_invalides"]), 3, "{j}");
    assert_eq!(u(&j["presentations"]), 1);
    assert_eq!(u(&j["rafraichissements_manques"]), 2);
    assert_eq!(a["correlation_journal"]["method"], "declare");
    // Options hors domaine : 64.
    for args in [
        vec!["--window", "-1"],
        vec!["--loss-threshold", "2"],
        vec!["--rx-offset-s", "0", "--rx-offset-s", "1"],
        vec!["--offset-uncertainty-s", "-1"],
    ] {
        let mut v = vec!["analyze-trace", trace.to_str().unwrap()];
        v.extend(args.iter().copied());
        let out = run(&v);
        assert_eq!(out.status.code(), Some(64), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Trace synthétique écrite à la main : reprise (deux traces, UTC des deux côtés), pause,
/// période sans symbole nouveau, recalage UTC avec un bilan `emission`, journal avec
/// rafraîchissements manqués coïncidant avec un changement de régime de pertes.
#[test]
fn utc_chaining_pause_and_txlog_correlation() {
    let dir = temp_dir("analyze-utc");
    let rx1 = dir.join("rx1.jsonl");
    let rx2 = dir.join("rx2.jsonl");
    let line = |run: &str, ns: u64, utc: &str, extra: &str| {
        format!(
            "{{\"run_id\":\"{run}\",\"monotonic_ns\":{ns},\"utc\":\"{utc}\",\"source\":\"materiel\",{extra}}}\n"
        )
    };
    let mut t1 = String::new();
    t1 += &line(
        "a",
        0,
        "2026-12-02T10:00:00.000Z",
        "\"event\":\"start\",\"lane\":null",
    );
    t1 += &line(
        "a",
        2_000_000_000,
        "2026-12-02T10:00:02.000Z",
        "\"event\":\"lock\",\"lane\":null",
    );
    // 30 relevés à 1 s : symboles nouveaux jusqu'à 10 s, puis plus rien jusqu'à 30 s.
    for k in 1..=30u64 {
        let uniq = k.min(10) * 100;
        let chunks = if k >= 10 { 1 } else { 0 };
        let fails = if k <= 15 { 0 } else { 400 * (k - 15) };
        t1 += &line(
            "a",
            k * 1_000_000_000,
            &format!("2026-12-02T10:00:{k:02}.000Z"),
            &format!("\"event\":\"progress\",\"lane\":null,\"packets_valid\":{},\"unique_symbols\":{uniq},\"verified_bytes\":{},\"verified_chunks\":{chunks},\"rs_failures\":{fails}", k * 1000, chunks * 262_144),
        );
        for lane in ["B", "H"] {
            t1 += &line(
                "a",
                k * 1_000_000_000,
                &format!("2026-12-02T10:00:{k:02}.000Z"),
                &format!("\"event\":\"progress\",\"lane\":\"{lane}\",\"packets_valid\":{},\"rs_failures\":{}", k * 500, fails / 2),
            );
        }
        if k == 20 {
            t1 += &line(
                "a",
                20_500_000_000,
                "2026-12-02T10:00:20.500Z",
                "\"event\":\"pause\",\"lane\":null",
            );
            t1 += &line(
                "a",
                22_500_000_000,
                "2026-12-02T10:00:22.500Z",
                "\"event\":\"resume\",\"lane\":null",
            );
        }
    }
    std::fs::write(&rx1, t1).unwrap();
    // Seconde trace, 60 s plus tard (UTC) : reprise puis chunk 2 à 5 s.
    let mut t2 = String::new();
    for k in 1..=5u64 {
        let chunks = if k == 5 { 2 } else { 1 };
        let extra = if k == 5 {
            "\"event\":\"complete\",\"status\":\"PASS\""
        } else {
            "\"event\":\"progress\""
        };
        t2 += &line(
            "b",
            k * 1_000_000_000,
            &format!("2026-12-02T10:01:{:02}.000Z", 30 + k),
            &format!("{extra},\"lane\":null,\"packets_valid\":{},\"unique_symbols\":{},\"verified_bytes\":{},\"verified_chunks\":{chunks},\"rs_failures\":0,\"cache_verified_bytes\":262144,\"optical_verified_bytes\":{}", k * 1000, 1000 + k * 100, chunks * 262_144, (chunks - 1) * 262_144),
        );
    }
    std::fs::write(&rx2, t2).unwrap();
    // Bilan émetteur au format emission, UTC de départ 10:00:00,5 (0,5 s après la trace 1).
    let tx = dir.join("tx.json");
    std::fs::write(
        &tx,
        r#"{"emission":{"emission_version":1,"profile":"P0","utc_start":"2026-12-02T10:00:00.500Z","duration_s":100.0,"paused_s":0.0,"presentations":12000,"missed_refreshes":3,"lanes":[{"lane":"B","active":true,"packets":18000,"packets_manifest":1125,"packets_data":16875},{"lane":"H","active":true,"packets":36000,"packets_manifest":2250,"packets_data":33750}],"totals":{"packets":54000,"codeword_bytes":5184000}}}"#,
    )
    .unwrap();
    // Journal : rafraîchissements manqués à 15,4 s émetteur (= 15,9 s récepteur).
    let log = dir.join("txlog.jsonl");
    let mut l = String::new();
    for p in 0..2000u64 {
        let t_ns = 1_000_000 + p * 50_000_000;
        let missed = u64::from(p == 308);
        l += &format!(
            "{{\"event\":\"present\",\"presentation\":{p},\"t_ns\":{t_ns},\"missed_refreshes\":{missed},\"states\":[{{\"lane\":\"B\",\"slot_first\":{},\"packets\":18}}]}}\n",
            p * 18
        );
    }
    std::fs::write(&log, l).unwrap();
    let a = run_json(
        &[
            "analyze-trace",
            &s(&rx1),
            &s(&rx2),
            "--tx",
            &s(&tx),
            "--txlog",
            &s(&log),
            "--json",
        ],
        0,
    );
    // Placement UTC : la trace 2 commence 90 s après la trace 1.
    assert_eq!(a["segments"][1]["placement"], "utc");
    assert!((fl(&a["segments"][1]["decalage_s"]) - 90.0).abs() < 1e-9);
    assert_eq!(a["bout_en_bout"]["ecarts_connus"], true);
    // Recalage UTC de l'émetteur : 0,5 s, incertitude déclarée par défaut 1 s.
    let rp = &a["rapprochement"];
    assert_eq!(rp["method"], "utc");
    assert!((fl(&rp["offset_s"]) - 0.5).abs() < 1e-9);
    assert_eq!(fl(&rp["uncertainty_s"]), 1.0);
    assert!(rp["brut_recu_correct_sur_affiche"].is_number());
    // Pause : 2 s comptées en pause.
    assert!((fl(&a["etats"]["pause_s"]) - 2.0).abs() < 1e-9);
    // Période sans symbole nouveau : 10 → 30 s (20 s), chunk 1.
    let st = &a["sans_symbole_nouveau"];
    let p = &st["periodes"][0];
    assert!((fl(&p["t_debut_s"]) - 10.0).abs() < 1e-9 && (fl(&p["t_fin_s"]) - 30.0).abs() < 1e-9);
    // Attente finale : chunk 1 à 10 s, chunk 2 à 90 + 5 s ; chunk repris non compté.
    let w = &a["attente_finale"];
    assert_eq!(u(&w["chunks_total"]), 2);
    assert!((fl(&w["attente_s"]) - 85.0).abs() < 1e-9);
    // Octets optiques : 262 144 (trace 1) + 262 144 (trace 2, hors repris).
    assert_eq!(u(&a["global_comptes"]["optical_bytes"]), 524_288);
    // Premier accrochage 2 s après le début de la trace 1.
    assert!((fl(&a["segments"][0]["temps_au_premier_accrochage_s"]) - 2.0).abs() < 1e-9);
    // Changement de régime de pertes vers 15 s, à moins de tolérance d'un manque (15,9 s).
    let c = &a["correlation_journal"];
    assert_eq!(c["method"], "utc");
    assert!(u(&c["changements_de_regime"]) >= 1);
    assert!(u(&c["changements_pres_d_un_manque"]) >= 1, "{c}");
    assert!(c["avertissement"]
        .as_str()
        .unwrap()
        .contains("NON synchronisées"));
    // Débit affiché par seconde depuis le journal : 18 paquets × 20 présentations × 96 o.
    let sec = &a["emission"]["par_seconde"][1];
    assert!((fl(&sec["brut_affiche_octet_s"]) - 18.0 * 20.0 * 96.0).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `logical` : entonnoir sans étage PHY (null, jamais 0) ; `decode-frames` : étage PHY rempli,
/// horloge des images. Les deux traces passent dans `analyze-trace`.
#[test]
fn logical_and_decode_frames_traces_carry_the_funnel() {
    let dir = temp_dir("analyze-logical");
    let file = dir.join("l.bin");
    let size = 50_000;
    random_file(&file, size, 21);
    let trace = dir.join("logical.jsonl");
    let r = run_json(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&dir.join("store")),
            "--loss",
            "0.05",
            "--trace",
            &s(&trace),
            "--progress",
            "0",
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS");
    let lines = read_jsonl(&trace);
    let funnels: Vec<&Value> = lines
        .iter()
        .filter(|l| !l["funnel"].is_null())
        .map(|l| &l["funnel"])
        .collect();
    // Relevé initial et relevé final.
    assert_eq!(funnels.len(), 2);
    for f in &funnels {
        assert!(f["phy_packets_valid"].is_null() && f["phy_frames_seen"].is_null());
        assert!(f["packets_manifest"].is_u64() && f["symbols_completed"].is_u64());
    }
    assert_eq!(u(&funnels[1]["bytes_verified"]), size);
    let a = run_json(&["analyze-trace", &s(&trace), "--json"], 0);
    assert_eq!(a["source"], "simulation");
    let g = &a["global"];
    assert!(g["brut_recu_correct_octet_s"].is_null() && g["rendement_rs"].is_null());
    assert!(g["nouveaux_octet_s"].is_number() && g["rendement_nouveaute"].is_number());
    let utile = fl(&g["utile_final_octet_s"]);
    assert!((utile * fl(&g["seconds"]) - size as f64).abs() < 1e-6 * size as f64);

    // decode-frames : 500 présentations PNG à 20 Hz, horloge des images (20 i/s déclarées).
    let frames = dir.join("frames");
    run_json(
        &[
            "export-frames",
            &s(&file),
            "--out",
            &s(&frames),
            "--count",
            "500",
            "--scale",
            "2",
            "--refresh",
            "20",
            "--json",
        ],
        0,
    );
    let dtrace = dir.join("replay.jsonl");
    let r = run_json(
        &[
            "decode-frames",
            &s(&frames),
            "--store",
            &s(&dir.join("store2")),
            "--trace",
            &s(&dtrace),
            "--progress-every",
            "20",
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS", "{r}");
    let lines = read_jsonl(&dtrace);
    let last = lines.last().unwrap();
    assert_eq!(last["event"], "complete");
    let f = &last["funnel"];
    assert_eq!(
        u(&f["phy_frames_seen"]),
        u(&r["frames_decoded"]) + u(&r["frames_unreadable"])
    );
    assert_eq!(u(&f["phy_packets_valid"]), u(&f["packets_accepted"]));
    assert!(lines.iter().any(|l| l["event"] == "tiles"));
    let a = run_json(
        &["analyze-trace", &s(&dtrace), "--window", "0", "--json"],
        0,
    );
    assert_eq!(a["segments"][0]["horloge"], "sim");
    assert_eq!(a["fenetres"].as_array().unwrap().len(), 0);
    let g = &a["global"];
    assert_eq!(fl(&g["rendement_rs"]), 1.0);
    let utile = fl(&g["utile_final_octet_s"]);
    assert!((utile * fl(&g["seconds"]) - size as f64).abs() < 1e-6 * size as f64);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------------------------
// Corrections après relecture (research/reports/M4_instrumentation_analyse.md §7)
// ---------------------------------------------------------------------------------------------

const CHUNK: u64 = 262_144;

/// Ligne de trace du récepteur à entonnoir (horloge monotone, source matérielle).
fn funnel_line(ns: u64, event: &str, funnel: Value) -> String {
    let mut l = serde_json::json!({
        "run_id": "r",
        "monotonic_ns": ns,
        "source": "materiel",
        "event": event,
        "lane": null,
        "funnel": funnel,
    });
    if event == "complete" {
        l["status"] = "PASS".into();
    }
    format!("{l}\n")
}

/// Somme sur les fenêtres de `utile_final_octet_s × seconds` (None si une fenêtre est inconnue).
fn windows_optical_bytes(a: &Value) -> Option<f64> {
    a["fenetres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            w["utile_final_octet_s"]
                .as_f64()
                .map(|r| r * fl(&w["seconds"]))
        })
        .sum()
}

/// Défaut 1 : reprise APRÈS le premier relevé (cas du récepteur Android : la trace démarre
/// avant le manifeste). Le débit utile global et le bout en bout restent connus.
#[test]
fn resume_after_first_sample_keeps_global_useful_rate() {
    let dir = temp_dir("analyze-resume-mid");
    let trace = dir.join("resume_mid.jsonl");
    let mut t = String::new();
    // 0 s : aucune session encore (ni créée ni reprise).
    t += &funnel_line(
        0,
        "progress",
        serde_json::json!({"funnel_version": 1, "phy_packets_valid": 0, "phy_rs_attempts": 0,
            "sessions_created": 0, "sessions_resumed": 0, "commit_entries_replayed": 0,
            "chunks_verified": 0, "bytes_verified": 0, "bytes_verified_optical": null}),
    );
    // 1 s : reprise, 7 chunks rejoués du disque, aucun octet optique.
    t += &funnel_line(
        1_000_000_000,
        "progress",
        serde_json::json!({"funnel_version": 1, "phy_packets_valid": 100, "phy_rs_attempts": 100,
            "sessions_created": 0, "sessions_resumed": 1, "commit_entries_replayed": 7,
            "chunks_verified": 7, "bytes_verified": 7 * CHUNK, "bytes_verified_optical": 0,
            "bytes_verified_resumed": 7 * CHUNK}),
    );
    // Puis un chunk optique toutes les 10 s jusqu'à 16/16.
    for k in 1..=9u64 {
        t += &funnel_line(
            (1 + 10 * k) * 1_000_000_000,
            if k == 9 { "complete" } else { "progress" },
            serde_json::json!({"funnel_version": 1, "phy_packets_valid": 100 + 20_000 * k,
                "phy_rs_attempts": 100 + 20_000 * k, "fragments_new": 8800 * k,
                "symbols_new": 1100 * k, "sessions_created": 0, "sessions_resumed": 1,
                "commit_entries_replayed": 7, "chunks_verified": 7 + k,
                "bytes_verified": (7 + k) * CHUNK, "bytes_verified_optical": k * CHUNK,
                "bytes_verified_resumed": 7 * CHUNK}),
        );
    }
    std::fs::write(&trace, t).unwrap();
    let a = run_json(
        &["analyze-trace", &s(&trace), "--window", "10", "--json"],
        0,
    );
    assert_eq!(a["segments"][0]["base"], "funnel");
    let optical = 9 * CHUNK;
    assert_eq!(
        a["global_comptes"]["optical_bytes"], optical,
        "{}",
        a["global_comptes"]
    );
    let g = &a["global"];
    let utile = fl(&g["utile_final_octet_s"]);
    assert!((utile * fl(&g["seconds"]) - optical as f64).abs() < 1e-6);
    let e = &a["bout_en_bout"];
    assert_eq!(u(&e["octets_optiques"]), optical);
    assert!((fl(&e["duree_jusqu_au_dernier_chunk_s"]) - 91.0).abs() < 1e-9);
    assert!((fl(&e["utile_jusqu_au_dernier_chunk_octet_s"]) - optical as f64 / 91.0).abs() < 1e-6);
    // Intervalle de la reprise : aucune session avant, une seule après ; ses octets optiques
    // (bytes_verified_optical de la nouvelle session) sont tous prouvés dans l'intervalle.
    assert_eq!(fl(&a["series"][0]["utile_final_octet_s"]), 0.0);
    // Les fenêtres se somment au global.
    let w = windows_optical_bytes(&a).expect("fenêtres toutes connues");
    assert!((w - optical as f64).abs() < 1e-6, "{w}");
    // Le chunk repris n'est pas un instant optique.
    assert_eq!(u(&a["instants_des_chunks"][0]["chunks"]), 8);

    // Reprise par-dessus une session déjà ouverte : les octets prouvés par l'ancienne session
    // dans l'intervalle sont inconnus ; l'intervalle et le global restent null (jamais 0).
    let trace2 = dir.join("resume_over_session.jsonl");
    let mut t = String::new();
    t += &funnel_line(
        0,
        "progress",
        serde_json::json!({"funnel_version": 1, "sessions_created": 1, "sessions_resumed": 0,
            "chunks_verified": 0, "bytes_verified": 0, "bytes_verified_optical": 0}),
    );
    for k in 1..=3u64 {
        t += &funnel_line(
            k * 1_000_000_000,
            "progress",
            serde_json::json!({"funnel_version": 1, "sessions_created": 1, "sessions_resumed": 1,
                "commit_entries_replayed": 2, "chunks_verified": 2 + k,
                "bytes_verified": (2 + k) * CHUNK, "bytes_verified_optical": k * CHUNK}),
        );
    }
    std::fs::write(&trace2, t).unwrap();
    let b = run_json(&["analyze-trace", &s(&trace2), "--json"], 0);
    assert!(b["series"][0]["utile_final_octet_s"].is_null());
    assert_eq!(fl(&b["series"][1]["utile_final_octet_s"]), CHUNK as f64);
    assert!(b["global_comptes"]["optical_bytes"].is_null());
    assert!(b["bout_en_bout"]["octets_optiques"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Défaut 2 : temps de calcul quasi linéaire jusqu'aux bornes annoncées. 200 000 relevés
/// (MAX_SAMPLES), 200 000 points de voie et 40 000 pauses : avant correction, plusieurs minutes
/// (quadratique : `finished_at`, `lane_losses`, chevauchement des pauses).
#[test]
fn long_trace_analysis_is_not_quadratic() {
    let dir = temp_dir("analyze-long");
    let trace = dir.join("long.jsonl");
    {
        let mut w =
            std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&trace).unwrap());
        for k in 0..200_000u64 {
            let ns = k * 1_000_000;
            writeln!(
                w,
                "{{\"monotonic_ns\":{ns},\"event\":\"progress\",\"lane\":null,\"packets_valid\":{k},\"rs_failures\":0,\"unique_symbols\":{}}}",
                k / 2
            )
            .unwrap();
            writeln!(
                w,
                "{{\"monotonic_ns\":{ns},\"event\":\"progress\",\"lane\":\"B\",\"packets_valid\":{k},\"rs_failures\":{}}}",
                k / 10
            )
            .unwrap();
            if k % 5 == 1 {
                writeln!(
                    w,
                    "{{\"monotonic_ns\":{},\"event\":\"pause\"}}",
                    ns + 100_000
                )
                .unwrap();
                writeln!(
                    w,
                    "{{\"monotonic_ns\":{},\"event\":\"resume\"}}",
                    ns + 400_000
                )
                .unwrap();
            }
        }
        w.flush().unwrap();
    }
    let len = std::fs::metadata(&trace).unwrap().len();
    assert!(len < 64 << 20, "{len}");
    let t0 = std::time::Instant::now();
    let a = run_json(&["analyze-trace", &s(&trace), "--window", "0", "--json"], 0);
    let secs = t0.elapsed().as_secs_f64();
    eprintln!("analyze-trace : {len} octets, {secs:.2} s");
    assert_eq!(u(&a["entrees"][0]["releves"]), 200_000);
    assert_eq!(u(&a["entrees"][0]["lignes_hors_bornes"]), 0);
    // 40 000 pauses de 0,3 ms.
    assert!((fl(&a["etats"]["pause_s"]) - 40_000.0 * 0.000_3).abs() < 1e-6);
    assert!(
        secs < 30.0,
        "analyse en {secs:.1} s : temps de calcul non linéaire"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Défaut 3 : sans fragment nouveau, l'interprétation dépend du taux d'échec RS de la période ;
/// « queue d'ordonnancement » n'est jamais affirmée comme établie.
#[test]
fn stall_interpretation_depends_on_rs_failure_rate() {
    let dir = temp_dir("analyze-stall");
    let trace = dir.join("stalls.jsonl");
    let mut t = String::new();
    let (mut att, mut valid, mut frag, mut sym) = (0u64, 0u64, 0u64, 0u64);
    for k in 0..=40u64 {
        if k > 0 {
            att += 1000;
            match k {
                // 5 → 20 s : 95 % d'échecs, aucun fragment nouveau.
                6..=20 => valid += 50,
                // 25 → 40 s : 1 % d'échecs, aucun fragment nouveau.
                26..=40 => valid += 990,
                _ => {
                    valid += 1000;
                    frag += 1000;
                    sym += 125;
                }
            }
        }
        t += &funnel_line(
            k * 1_000_000_000,
            "progress",
            serde_json::json!({"funnel_version": 1, "phy_rs_attempts": att,
                "phy_packets_valid": valid, "phy_rs_failures": att - valid,
                "packets_accepted": valid, "fragments_new": frag,
                "fragments_duplicate": valid - frag, "symbols_new": sym,
                "sessions_created": 1, "chunks_verified": 0, "bytes_verified": 0,
                "bytes_verified_optical": 0}),
        );
    }
    std::fs::write(&trace, t).unwrap();
    let a = run_json(&["analyze-trace", &s(&trace), "--json"], 0);
    let p = a["sans_symbole_nouveau"]["periodes"].as_array().unwrap();
    assert_eq!(p.len(), 2, "{p:?}");
    let lossy = &p[0];
    assert!((fl(&lossy["t_debut_s"]) - 5.0).abs() < 1e-9);
    assert!((fl(&lossy["taux_echec_rs"]) - 0.95).abs() < 1e-12);
    let txt = lossy["interpretation"].as_str().unwrap();
    assert!(txt.contains("ne peuvent pas être exclus"), "{txt}");
    assert!(!txt.contains("pas une perte optique"), "{txt}");
    let clean = &p[1];
    assert!((fl(&clean["taux_echec_rs"]) - 0.01).abs() < 1e-12);
    let txt = clean["interpretation"].as_str().unwrap();
    assert!(
        txt.contains("queue d'ordonnancement") && txt.contains("probable"),
        "{txt}"
    );
    assert!(txt.contains("journal de l'émetteur"), "{txt}");
    assert!(!txt.contains("pas une perte optique"), "{txt}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Défaut 4 : lignes par voie de `vorqalux-lab sim` (incréments, `mode = optical-sim`) : le premier
/// point porte les captures depuis l'origine du segment et doit être compté.
#[test]
fn optical_sim_first_lane_point_is_counted() {
    let dir = temp_dir("analyze-sim-lanes");
    let trace = dir.join("sim_lanes.jsonl");
    let mut t = String::new();
    for k in 0..=3u64 {
        let ns = k * 1_000_000_000;
        if k > 0 {
            t += &format!(
                "{{\"run_id\":\"s\",\"mode\":\"optical-sim\",\"source\":\"simulation\",\"sim_time_ns\":{ns},\"event\":\"progress\",\"lane\":\"B\",\"packets_valid\":100,\"rs_failures\":{}}}\n",
                10 * k
            );
        }
        t += &format!(
            "{{\"run_id\":\"s\",\"mode\":\"optical-sim\",\"source\":\"simulation\",\"sim_time_ns\":{ns},\"event\":\"progress\",\"lane\":null,\"funnel\":{{\"funnel_version\":1,\"phy_packets_valid\":{},\"phy_rs_failures\":{},\"phy_rs_attempts\":{}}}}}\n",
            100 * k,
            10 * k,
            110 * k
        );
    }
    std::fs::write(&trace, t).unwrap();
    let a = run_json(&["analyze-trace", &s(&trace), "--json"], 0);
    let b = &a["pertes_par_voie"]["voies"][0];
    assert_eq!(b["voie"], "B");
    assert_eq!(u(&b["captures_valides"]), 300, "{b}");
    assert_eq!(u(&b["echecs"]), 30);
    assert_eq!(
        u(&b["captures_valides"]),
        u(&a["global_comptes"]["packets_valid"])
    );
    assert!((fl(&b["captures_valides_par_s"]) - 100.0).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Défaut 5 : captures après la fin du transfert hors du débit par seconde (même base que la
/// durée observée) ; total brut gardé à part.
#[test]
fn lane_rate_excludes_captures_after_completion() {
    let dir = temp_dir("analyze-after-complete");
    let trace = dir.join("after.jsonl");
    let mut t = String::new();
    for k in 0..=10u64 {
        let ns = k * 1_000_000_000;
        let chunks = u64::from(k >= 5);
        let event = if k == 5 { "complete" } else { "progress" };
        let status = if k == 5 { ",\"status\":\"PASS\"" } else { "" };
        t += &format!(
            "{{\"run_id\":\"m\",\"monotonic_ns\":{ns},\"source\":\"materiel\",\"event\":\"{event}\"{status},\"lane\":null,\"packets_valid\":{},\"rs_failures\":0,\"unique_symbols\":{},\"verified_bytes\":{},\"verified_chunks\":{chunks},\"optical_verified_bytes\":{}}}\n",
            100 * k,
            10 * k.min(5),
            chunks * CHUNK,
            chunks * CHUNK
        );
        t += &format!(
            "{{\"run_id\":\"m\",\"monotonic_ns\":{ns},\"source\":\"materiel\",\"event\":\"progress\",\"lane\":\"B\",\"packets_valid\":{},\"rs_failures\":0}}\n",
            100 * k
        );
    }
    std::fs::write(&trace, t).unwrap();
    let a = run_json(&["analyze-trace", &s(&trace), "--json"], 0);
    let b = &a["pertes_par_voie"]["voies"][0];
    assert_eq!(u(&b["captures_valides"]), 1000, "total brut");
    assert_eq!(u(&b["captures_valides_observees"]), 500, "{b}");
    assert!(
        (fl(&b["captures_valides_par_s"]) - 100.0).abs() < 1e-9,
        "{b}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
