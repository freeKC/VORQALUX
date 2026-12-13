//! Journal `--txlog` RÉELLEMENT écrit par `vorqalux simulate` (fixture
//! `tests/fixtures/txlog_simulate/`, commande exacte dans son README) : le schéma de lecture de
//! la CLI l'accepte ligne à ligne et le restitue à l'identique, `analyze-trace` le lit sans ligne
//! invalide, et le journal de l'émetteur simulé de `vorqalux-lab sim` a la même forme.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{random_file, run_json, s, temp_dir};
use serde_json::Value;
use vorqalux_cli::emission::PresentLine;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/txlog_simulate")
        .join(name)
}

fn lines(path: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("ligne JSON"))
        .collect()
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn real_vorqalux_tx_journal_is_read_exactly() {
    let log = lines(&fixture("journal.jsonl"));
    let presents: Vec<&Value> = log.iter().filter(|l| l["event"] == "present").collect();
    let end = log.last().unwrap();
    assert_eq!(end["event"], "end");
    let e = &end["emission"];
    assert_eq!(presents.len() as u64, e["presentations"].as_u64().unwrap());
    let mut data = [0u64; 4];
    for (i, raw) in presents.iter().enumerate() {
        let p: PresentLine = serde_json::from_value((*raw).clone())
            .unwrap_or_else(|err| panic!("ligne {i} refusée : {err}"));
        // `interval_ns` absent (pas null, pas 0) de la première ligne seulement.
        assert_eq!(raw.get("interval_ns").is_some(), i > 0);
        assert_eq!(p.interval_ns.is_some(), i > 0);
        assert_eq!(p.presentation, i as u64, "rang de la présentation réelle");
        assert!(p.logical.is_some_and(|n| n <= p.presentation));
        // Aller-retour exact : aucun champ perdu, aucun champ fabriqué.
        let back = serde_json::to_value(&p).unwrap();
        assert_eq!(&back, *raw, "ligne {i}");
        for st in &p.states {
            let lane = usize::from(st.lane);
            assert!(lane < 4);
            let d = st.data.expect("champ data");
            assert_eq!(
                st.packets,
                st.manifest.unwrap() + d + st.idle.unwrap(),
                "partition"
            );
            assert_eq!(d, st.source.unwrap() + st.repair.unwrap());
            data[lane] += d;
        }
    }
    // Prolongations et rafraîchissements manqués injectés par la commande de la fixture.
    assert!(presents.iter().any(|p| p["underflow"] == true));
    assert!(presents
        .iter()
        .any(|p| p["missed_refreshes"].as_u64() > Some(0)));
    for (i, l) in e["lanes"].as_array().unwrap().iter().enumerate() {
        assert_eq!(data[i], l["packets_data"].as_u64().unwrap(), "voie {i}");
    }

    // `analyze-trace` : trace logique quelconque + journal et bilan de la fixture.
    let dir = temp_dir("txlog-fixture");
    let file = dir.join("f.bin");
    random_file(&file, 30_000, 5);
    let trace = dir.join("rx.jsonl");
    run_json(
        &[
            "logical",
            &s(&file),
            "--store",
            &s(&dir.join("st")),
            "--trace",
            &s(&trace),
            "--json",
        ],
        0,
    );
    let a = run_json(
        &[
            "analyze-trace",
            &s(&trace),
            "--tx",
            &s(&fixture("bilan.json")),
            "--txlog",
            &s(&fixture("journal.jsonl")),
            "--json",
        ],
        0,
    );
    let j = &a["emission"]["journal"];
    assert_eq!(j["lignes_invalides"], 0, "{j}");
    assert_eq!(j["lignes_trop_longues"], 0);
    assert_eq!(j["presentations"], e["presentations"]);
    assert_eq!(j["presentations_sans_intervalle"], 1);
    assert_eq!(j["etats_sans_donnees"], 0);
    assert_eq!(j["etats_voie_inconnue"], 0);
    for (i, v) in data.iter().enumerate() {
        assert_eq!(j["paquets_donnees_par_voie"][i].as_u64(), Some(*v));
    }
    assert_eq!(
        j["rafraichissements_manques"], e["missed_refreshes"],
        "manques"
    );
    assert_eq!(a["emission"]["format"], "emission");
    assert_eq!(a["emission"]["source"], "simulation");
    // Pas d'heure UTC en simulation : aucun recalage fabriqué.
    assert_eq!(a["rapprochement"]["method"], "aucun");
    // Trace logique sans ligne `packets` : perte par paquet émis absente (null).
    assert!(a["perte_par_paquet_emis"].is_null());

    // Même forme pour l'émetteur simulé de `vorqalux-lab sim` : mêmes clés par ligne `present` et
    // par état, `interval_ns` absent de la première ligne.
    let small = dir.join("small.bin");
    random_file(&small, 20_000, 9);
    let sim_log = dir.join("sim_txlog.jsonl");
    let r = run_json(
        &[
            "sim",
            &s(&small),
            "--store",
            &s(&dir.join("st2")),
            "--preset",
            "ideal",
            "--screen",
            "960x540",
            "--resolution",
            "960x540",
            "--tx-log",
            &s(&sim_log),
            "--json",
        ],
        0,
    );
    assert_eq!(r["status"], "PASS");
    let sim = lines(&sim_log);
    let sim_presents: Vec<&Value> = sim.iter().filter(|l| l["event"] == "present").collect();
    assert!(sim_presents[0].get("interval_ns").is_none());
    let tx_keys = keys(presents[1]);
    let tx_state_keys = keys(&presents[0]["states"][0]);
    for (i, p) in sim_presents.iter().enumerate() {
        let mut k = keys(p);
        if i == 0 {
            k.insert("interval_ns".into());
        }
        assert_eq!(k, tx_keys, "ligne present {i} de vorqalux-lab sim");
        for st in p["states"].as_array().unwrap() {
            assert_eq!(keys(st), tx_state_keys);
        }
        let back: PresentLine = serde_json::from_value((*p).clone()).unwrap();
        assert_eq!(&serde_json::to_value(&back).unwrap(), *p);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
