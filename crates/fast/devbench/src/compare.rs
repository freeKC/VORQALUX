//! Commande `compare` : le calcul est-il le MÊME ? Compare l'empreinte des états d'un réglage
//! d'une sortie `stages` (JSON) à celle recalculée depuis le `etats.csv` de `vorqalux
//! fast-decode` sur le même jeu et la même plage, et/ou chaque réglage à celui d'une autre sortie
//! `stages` (PC contre téléphone : même décodage exigé, identité au bit près rapportée).

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::stages::state_line;
use crate::util::Fingerprint;

/// Lignes d'état (texte de `empreinte_etats`) recalculées depuis `etats.csv`.
pub fn lines_from_etats_csv(text: &str) -> Result<Vec<String>, String> {
    let mut it = text.lines();
    let head: Vec<&str> = it.next().ok_or("etats.csv vide")?.split(',').collect();
    let col = |k: &str| -> Result<usize, String> {
        head.iter()
            .position(|h| h.trim() == k)
            .ok_or_else(|| format!("etats.csv : colonne « {k} » absente"))
    };
    let ix = [
        col("compteur")?,
        col("epoque")?,
        col("blocs")?,
        col("decodes")?,
        col("non_convergents")?,
        col("crc_faux")?,
        col("effaces")?,
        col("entete_rejete")?,
        col("iterations_moyennes")?,
        col("iterations_max")?,
    ];
    let mut out = Vec::new();
    for (n, l) in it.enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = l.split(',').collect();
        let g = |i: usize| -> Result<&str, String> {
            f.get(ix[i])
                .map(|s| s.trim())
                .ok_or_else(|| format!("etats.csv, ligne {} incomplète", n + 2))
        };
        out.push(state_line(
            g(0)?,
            g(1)?,
            g(2)?,
            g(3)?,
            g(4)?,
            g(5)?,
            g(6)?,
            g(7)?,
            g(8)?,
            g(9)?,
        ));
    }
    Ok(out)
}

fn digest(lines: &[String]) -> String {
    let mut f = Fingerprint::default();
    for l in lines {
        f.add(l.as_bytes());
    }
    f.finish()
}

fn load(p: &Path) -> Result<Value, String> {
    serde_json::from_str(
        &fs::read_to_string(p).map_err(|e| format!("lecture de {} : {e}", p.display()))?,
    )
    .map_err(|e| format!("{} illisible : {e}", p.display()))
}

/// Réglage `name` d'une sortie `stages` (à défaut, le premier).
fn setting<'a>(j: &'a Value, name: Option<&str>) -> Option<&'a Value> {
    let v = j["reglages"].as_array()?;
    match name {
        Some(n) => v.iter().find(|x| x["nom"].as_str() == Some(n)),
        None => v.first(),
    }
}

/// Exécute la comparaison ; rend (JSON, texte, accord).
///
/// - `--etats` : l'empreinte des états du réglage `config` (défaut `complet`, celui de
///   `fast-decode` hors ligne) doit être celle du `etats.csv`.
/// - `--other` : chaque réglage présent des deux côtés est comparé à deux niveaux :
///   « identique » (empreintes des blocs et des états, itérations comprises, au bit près) et
///   « même décodage » (`empreinte_decodage` : charges, pertes par cause, sans les itérations).
///   Seul un DÉCODAGE différent est un désaccord ; un écart d'itérations seul (fonctions de
///   libm différentes entre bionic et le CRT Windows, par exemple) est un avertissement.
pub fn run(
    stages: &Path,
    other: Option<&Path>,
    etats: Option<&Path>,
    config: Option<&str>,
) -> Result<(Value, String, bool), String> {
    let a = load(stages)?;
    let mut ok = a["identiques_entre_repetitions_et_copies"]
        .as_bool()
        .unwrap_or(false);
    let mut text = String::new();
    let mut j = json!({
        "stages": stages.display().to_string(),
        "stable_entre_repetitions": ok,
    });
    let names: Vec<String> = a["reglages"]
        .as_array()
        .map(|v| {
            v.iter()
                .filter_map(|x| x["nom"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        return Err("sortie stages sans réglage (format antérieur ?)".into());
    }
    for n in &names {
        let fa = &setting(&a, Some(n)).ok_or("réglage introuvable")?["decodage"];
        text.push_str(&format!(
            "stages, réglage {n} : {} états, {} / {} blocs, empreinte_decodage {}, empreinte_etats {}, empreinte_blocs {}\n",
            fa["etats"],
            fa["blocs_decodes"],
            fa["blocs_affiches"],
            fa["empreinte_decodage"].as_str().unwrap_or("-"),
            fa["empreinte_etats"].as_str().unwrap_or("-"),
            fa["empreinte_blocs"].as_str().unwrap_or("-"),
        ));
    }
    text.push_str(&format!("stable entre répétitions et copies : {ok}\n"));
    if let Some(p) = etats {
        let want = config.unwrap_or("complet");
        let sa = setting(&a, Some(want))
            .ok_or_else(|| format!("réglage « {want} » absent de la sortie stages"))?;
        let a_states = sa["decodage"]["empreinte_etats"].as_str().unwrap_or("");
        let a_lines: Vec<String> = sa["etats_lignes"]
            .as_str()
            .unwrap_or("")
            .split_inclusive('\n')
            .map(String::from)
            .collect();
        let csv = fs::read_to_string(p).map_err(|e| format!("lecture de {} : {e}", p.display()))?;
        let lines = lines_from_etats_csv(&csv)?;
        let d = digest(&lines);
        let same = d == a_states;
        let first_diff = a_lines
            .iter()
            .zip(lines.iter())
            .position(|(x, y)| x != y)
            .or((a_lines.len() != lines.len()).then_some(a_lines.len().min(lines.len())));
        text.push_str(&format!(
            "fast-decode etats.csv contre le réglage {want} : {} états, empreinte_etats {} : {}\n",
            lines.len(),
            d,
            if same { "IDENTIQUE" } else { "DIFFÉRENTE" }
        ));
        if let Some(k) = first_diff {
            text.push_str(&format!(
                "  première différence à l'état {} : stages « {} » / fast-decode « {} »\n",
                k,
                a_lines.get(k).map_or("-", |s| s.trim_end()),
                lines.get(k).map_or("-", |s| s.trim_end())
            ));
        }
        ok &= same;
        j["fast_decode"] = json!({
            "etats_csv": p.display().to_string(),
            "reglage": want,
            "etats": lines.len(),
            "empreinte_etats": d,
            "identique": same,
            "premiere_difference": first_diff,
        });
    }
    if let Some(p) = other {
        let b = load(p)?;
        let mut rows = Vec::new();
        for n in &names {
            let Some(sb) = setting(&b, Some(n)) else {
                text.push_str(&format!(
                    "autre sortie ({}) : réglage {n} absent : NON COMPARÉ\n",
                    p.display()
                ));
                ok = false;
                rows.push(json!({"reglage": n, "compare": false}));
                continue;
            };
            let fa = &setting(&a, Some(n)).ok_or("réglage introuvable")?["decodage"];
            let fb = &sb["decodage"];
            let g = |f: &Value, k: &str| f[k].as_str().unwrap_or("").to_string();
            let bits = g(fa, "empreinte_blocs") == g(fb, "empreinte_blocs")
                && g(fa, "empreinte_etats") == g(fb, "empreinte_etats");
            let decode = !g(fa, "empreinte_decodage").is_empty()
                && g(fa, "empreinte_decodage") == g(fb, "empreinte_decodage");
            let verdict = match (bits, decode) {
                (true, true) => "IDENTIQUE (au bit près)",
                (false, true) => "MÊME DÉCODAGE (itérations différentes : avertissement)",
                _ => "DÉCODAGE DIFFÉRENT",
            };
            text.push_str(&format!(
                "autre sortie ({}), réglage {n} : empreinte_decodage {} contre {} : {verdict}\n",
                p.display(),
                g(fa, "empreinte_decodage"),
                g(fb, "empreinte_decodage"),
            ));
            ok &= decode;
            rows.push(json!({
                "reglage": n,
                "compare": true,
                "identique_au_bit": bits,
                "meme_decodage": decode,
                "empreinte_decodage": [g(fa, "empreinte_decodage"), g(fb, "empreinte_decodage")],
                "empreinte_blocs": [g(fa, "empreinte_blocs"), g(fb, "empreinte_blocs")],
            }));
        }
        j["autre"] = json!({"stages": p.display().to_string(), "reglages": rows});
    }
    j["accord"] = json!(ok);
    text.push_str(&format!(
        "VERDICT : {}\n",
        if ok { "ACCORD" } else { "DÉSACCORD" }
    ));
    Ok((j, text, ok))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_lines_match_the_stage_format() {
        let csv = "compteur,epoque,code,mire,etiquette,images,cellules_observees,cellules,references_accord,blocs,decodes,non_convergents,crc_faux,effaces,entete_rejete,iterations_moyennes,iterations_max,etalonnage_ms\n\
                   17,1,3,0,abcd,2,10,10,5,58,58,0,0,0,0,5.43,9,1.0\n";
        let l = lines_from_etats_csv(csv).unwrap();
        assert_eq!(l, vec!["17,1,58,58,0,0,0,0,5.43,9\n".to_string()]);
        assert!(lines_from_etats_csv("a,b\n1,2\n").is_err());
    }
}
