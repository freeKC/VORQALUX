# Données de la campagne de fuzzing du 2026-12-28

Rapport : [`../../FUZZING_campagne_2026-12-28.md`](../../FUZZING_campagne_2026-12-28.md).

- `bilan_campagne.tsv` : bilan écrit par `tools/fuzz.sh --toutes --duree 1800 --jobs 8` (26 cibles).
- `bilan_relances.tsv` : bilans des deux cibles relancées après correction (`fontaine`, `merkle`),
  mis bout à bout ; chacun garde sa ligne d'en-tête.

Colonnes : cible, code de retour, durée en secondes, exécutions, compteur d'arêtes de libFuzzer,
entrées du corpus, entrées fautives nouvelles, entrées fautives en tout.
