//! Verdict de repli d'une réception FF1 sans fichier publié (fonction pure).
//!
//! Règle commune à la fin de session du runtime (`IngestCore::verdict`) et au rejeu cadencé de
//! la CLI de recherche (`fast-decode --realtime`, `apps/cli/src/fastrealtime.rs`), qui
//! l'appliquaient chacun dans une copie identique (MIG-7c, duplication n° 1). Le verdict d'un
//! fichier publié (SHA-256 relu) et le suffixe « temps réel NON TENU » restent propres à chaque
//! appelant. Le rejeu hors ligne de la CLI (`fast-decode` sans `--realtime`) garde son propre
//! repli, plus détaillé. Hors liste blanche : aucune promesse de stabilité.

/// Statut et motif d'une réception terminée SANS fichier publié, par ordre de priorité :
/// manifeste refusé (`refusal`, motif rendu tel quel), récepteur suspendu (`suspended` : état
/// `Error` du récepteur logique), rien reçu (aucun symbole ni manifeste remis par l'ingestion),
/// sinon réception incomplète avec le nombre de chunks vérifiés.
pub fn fallback_verdict(
    refusal: Option<&str>,
    suspended: bool,
    symbols: u64,
    manifests: u64,
    verified: u32,
) -> (String, String) {
    if let Some(r) = refusal {
        return ("REFUSED".into(), r.into());
    }
    if suspended {
        return ("SUSPENDED".into(), "session suspendue".into());
    }
    if symbols == 0 && manifests == 0 {
        return ("NOTHING_RECEIVED".into(), "rien reçu".into());
    }
    ("INCOMPLETE".into(), format!("{verified} chunks vérifiés"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entrées de `fallback_verdict`, puis (statut, motif) attendus.
    type Case<'a> = ((Option<&'a str>, bool, u64, u64, u32), (&'a str, &'a str));

    /// Table des cas : les quatre statuts, puis l'ordre de priorité entre eux.
    #[test]
    fn fallback_verdict_table() {
        let refus = "manifeste refusé : fichier trop grand";
        let cases: &[Case] = &[
            // Un statut par cas.
            ((Some(refus), false, 0, 0, 0), ("REFUSED", refus)),
            ((None, true, 0, 0, 0), ("SUSPENDED", "session suspendue")),
            ((None, false, 0, 0, 0), ("NOTHING_RECEIVED", "rien reçu")),
            ((None, false, 10, 1, 3), ("INCOMPLETE", "3 chunks vérifiés")),
            // Symboles sans manifeste, manifeste sans symbole : reçu, donc incomplet.
            ((None, false, 5, 0, 0), ("INCOMPLETE", "0 chunks vérifiés")),
            ((None, false, 0, 1, 0), ("INCOMPLETE", "0 chunks vérifiés")),
            // Priorité : refus avant suspension, suspension avant « rien reçu ».
            ((Some(refus), true, 0, 0, 0), ("REFUSED", refus)),
            ((Some(refus), true, 10, 1, 3), ("REFUSED", refus)),
            ((None, true, 10, 1, 3), ("SUSPENDED", "session suspendue")),
            ((Some(""), false, 10, 1, 3), ("REFUSED", "")),
        ];
        for &((refusal, suspended, symbols, manifests, verified), (status, reason)) in cases {
            assert_eq!(
                fallback_verdict(refusal, suspended, symbols, manifests, verified),
                (status.to_string(), reason.to_string()),
                "{refusal:?} {suspended} {symbols} {manifests} {verified}"
            );
        }
    }
}
