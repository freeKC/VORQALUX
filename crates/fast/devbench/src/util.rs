//! Petits outils communs : statistiques d'ordre, empreintes SHA-256, horloge, arguments.

use std::time::Instant;

use sha2::{Digest, Sha256};

/// Millisecondes écoulées depuis `t`.
pub fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Hexadécimal minuscule.
pub fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(2 * b.len());
    for x in b {
        let _ = write!(s, "{x:02x}");
    }
    s
}

/// SHA-256 en hexadécimal.
pub fn sha256_hex(b: &[u8]) -> String {
    hex(Sha256::digest(b).as_slice())
}

/// Accumulateur SHA-256 (empreintes des blocs décodés).
pub struct Fingerprint(Sha256);

impl Default for Fingerprint {
    fn default() -> Self {
        Fingerprint(Sha256::new())
    }
}

impl Fingerprint {
    /// Ajoute des octets.
    pub fn add(&mut self, b: &[u8]) {
        self.0.update(b);
    }

    /// Ajoute un entier (petit-boutiste, 8 octets).
    pub fn add_u64(&mut self, v: u64) {
        self.0.update(v.to_le_bytes());
    }

    /// Empreinte finale (hexadécimal).
    pub fn finish(self) -> String {
        hex(self.0.finalize().as_slice())
    }
}

/// Statistiques d'ordre d'une série (ms ou autre unité).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// Effectif.
    pub n: usize,
    /// Moyenne.
    pub mean: f64,
    /// Médiane (rang le plus proche).
    pub p50: f64,
    /// 95ᵉ centile (rang le plus proche).
    pub p95: f64,
    /// Maximum.
    pub max: f64,
    /// Minimum.
    pub min: f64,
}

/// Centile `q` (0 à 1) d'une série TRIÉE, méthode du rang le plus proche (`⌈q·n⌉`) : pas
/// d'interpolation, la valeur rendue a été observée.
pub fn percentile_sorted(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let r = (q * v.len() as f64).ceil() as usize;
    v[r.clamp(1, v.len()) - 1]
}

impl Summary {
    /// Résumé de `v` (les NaN sont ignorés).
    pub fn of(v: &[f64]) -> Summary {
        let mut s: Vec<f64> = v.iter().copied().filter(|x| !x.is_nan()).collect();
        if s.is_empty() {
            return Summary {
                n: 0,
                mean: f64::NAN,
                p50: f64::NAN,
                p95: f64::NAN,
                max: f64::NAN,
                min: f64::NAN,
            };
        }
        s.sort_by(f64::total_cmp);
        Summary {
            n: s.len(),
            mean: s.iter().sum::<f64>() / s.len() as f64,
            p50: percentile_sorted(&s, 0.5),
            p95: percentile_sorted(&s, 0.95),
            max: s[s.len() - 1],
            min: s[0],
        }
    }

    /// Objet JSON (valeurs arrondies au µs ; `null` si la série est vide).
    pub fn json(&self) -> serde_json::Value {
        let r = |x: f64| -> serde_json::Value {
            if x.is_finite() {
                serde_json::json!((x * 1000.0).round() / 1000.0)
            } else {
                serde_json::Value::Null
            }
        };
        serde_json::json!({
            "n": self.n,
            "moyenne": r(self.mean),
            "p50": r(self.p50),
            "p95": r(self.p95),
            "max": r(self.max),
            "min": r(self.min),
        })
    }

    /// Ligne de texte « p50 / p95 / max (moyenne, n) ».
    pub fn line(&self) -> String {
        if self.n == 0 {
            return "-".into();
        }
        format!(
            "p50 {:8.3}  p95 {:8.3}  max {:8.3}  (moy. {:8.3}, n = {})",
            self.p50, self.p95, self.max, self.mean, self.n
        )
    }
}

/// Arguments `--clé valeur` et drapeaux `--clé`.
pub struct Args {
    v: Vec<String>,
}

impl Args {
    /// Arguments après la sous-commande.
    pub fn new(v: Vec<String>) -> Args {
        Args { v }
    }

    /// Valeur de `--k`.
    pub fn get(&self, k: &str) -> Option<String> {
        self.v
            .iter()
            .position(|x| x == k)
            .and_then(|p| self.v.get(p + 1).cloned())
    }

    /// Valeur entière de `--k` ; erreur si illisible.
    pub fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> Result<T, String> {
        match self.get(k) {
            None => Ok(default),
            Some(s) => s
                .parse()
                .map_err(|_| format!("{k} : valeur « {s} » illisible")),
        }
    }

    /// Drapeau `--k` présent.
    pub fn flag(&self, k: &str) -> bool {
        self.v.iter().any(|x| x == k)
    }

    /// Options inconnues (contrôle de saisie) : tout `--x` absent de `known`.
    pub fn unknown(&self, known: &[&str]) -> Vec<String> {
        self.v
            .iter()
            .filter(|x| x.starts_with("--") && !known.contains(&x.as_str()))
            .cloned()
            .collect()
    }
}

/// Plage d'images `a..b` (rangs de `frames.jsonl`, `b` exclu) ; `a..` sans fin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    /// Premier rang.
    pub start: u64,
    /// Rang de fin exclu.
    pub end: Option<u64>,
}

impl Range {
    /// Lit `a..b` ou `a..`.
    pub fn parse(s: &str) -> Result<Range, String> {
        let (a, b) = s
            .split_once("..")
            .ok_or_else(|| format!("plage « {s} » : forme a..b attendue"))?;
        let start = a
            .trim()
            .parse()
            .map_err(|_| format!("plage « {s} » : début illisible"))?;
        let end = if b.trim().is_empty() {
            None
        } else {
            Some(
                b.trim()
                    .parse()
                    .map_err(|_| format!("plage « {s} » : fin illisible"))?,
            )
        };
        if end.is_some_and(|e| e <= start) {
            return Err(format!("plage « {s} » vide"));
        }
        Ok(Range { start, end })
    }

    /// Le rang `r` est dans la plage.
    pub fn contains(&self, r: u64) -> bool {
        r >= self.start && self.end.is_none_or(|e| r < e)
    }

    /// Texte `a..b`.
    pub fn text(&self) -> String {
        format!(
            "{}..{}",
            self.start,
            self.end.map_or(String::new(), |e| e.to_string())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_rank_percentiles() {
        let v: Vec<f64> = (1..=20).map(f64::from).collect();
        let s = Summary::of(&v);
        assert_eq!(s.p50, 10.0);
        assert_eq!(s.p95, 19.0);
        assert_eq!(s.max, 20.0);
        assert_eq!(s.n, 20);
        assert_eq!(Summary::of(&[]).n, 0);
        assert_eq!(Summary::of(&[3.0, f64::NAN]).n, 1);
    }

    #[test]
    fn ranges() {
        let r = Range::parse("10..36").unwrap();
        assert!(r.contains(10) && r.contains(35) && !r.contains(36) && !r.contains(9));
        assert_eq!(Range::parse("5..").unwrap().end, None);
        assert!(Range::parse("5..5").is_err());
        assert!(Range::parse("x").is_err());
    }

    #[test]
    fn sha_is_standard() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
