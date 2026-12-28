# Fuzzing des parseurs et des décodeurs

Ligne `IND-I5-04` de [`docs/backlog.csv`](../docs/backlog.csv) ; surfaces et protections :
[`docs/security/THREAT_MODEL.md`](../docs/security/THREAT_MODEL.md).

État au 2026-12-28 : les cibles et leurs essais stables tournent ; les 26 enveloppes libFuzzer sont
compilées sous Linux, et une première campagne a eu lieu (30 minutes et 8 processus par cible) : aucun
défaut du produit trouvé, deux cibles corrigées. Rapport :
[`research/reports/FUZZING_campagne_2026-12-28.md`](../research/reports/FUZZING_campagne_2026-12-28.md).

| Dossier | Contenu |
|---|---|
| `cibles/` | paquet `vq-fuzz-cibles`, Rust stable : une fonction `cible_xxx(&[u8])` par surface, la liste `CIBLES`, les graines, les essais |
| `cibles/capi_rx/` | les sources de `crates/capi/rx` compilées en bibliothèque Rust |
| `fuzz_targets/`, `Cargo.toml` | enveloppes libFuzzer, disposition de `cargo fuzz` : une ligne d'appel chacune |
| `graines/` | entrées valides de départ, un dossier par cible (`corpus/`, `artifacts/` et `coverage/` ne sont pas suivis) |

Ces paquets sont hors du workspace : son `Cargo.lock` ne change pas. Il est copié à côté de chaque
`Cargo.toml` avant la construction, par le script ou à la main, et n'est pas suivi ici.

## Essais stables, sur tout système

```sh
tools/fuzz.sh --essais
```

Ils passent chaque cible sur ses graines, sur 3 000 mutations pseudo-aléatoires au plus (40 secondes au
plus par cible) et sur des octets quelconques, en bornant la durée et le pic d'allocation. Rien n'est
guidé par la couverture : ce n'est pas du fuzzing. Réglages (nombre, durée, graine, cible) : en tête de
`cibles/tests/essais.rs`.

## Fuzzing, sous Linux

Il faut une chaîne Rust nightly, un compilateur C++ et `cargo-fuzz` :

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
tools/fuzz.sh --construit                              # compile les 26 enveloppes
tools/fuzz.sh ingestion_ff1 --duree 3600 --jobs 8      # une cible
tools/fuzz.sh --toutes --duree 1800 --jobs 8           # toutes, avec un bilan
```

Le bilan est dans `fuzz/artifacts/bilan-DATE.tsv`. Une entrée fautive se rejoue par
`cargo +nightly fuzz run --release CIBLE fuzz/artifacts/CIBLE/ENTREE` et se réduit par
`cargo +nightly fuzz tmin --release CIBLE fuzz/artifacts/CIBLE/ENTREE`. `--release` est voulu : le profil
de `fuzz/Cargo.toml` garde les contrôles de débordement, sauf dans `raptorq`, trop lent avec eux.

Sous libFuzzer, une panique que le produit rattrape (bibliothèque RaptorQ, décodeur JPEG) arrête aussi
le programme : elle est signalée, ce qui est voulu.

## Ajouter une cible

1. Une fonction `cible_nom` dans `cibles/src/`, sa ligne dans `cibles!` (`cibles/src/lib.rs`) et ses
   graines dans `cibles/src/graines.rs`.
2. `fuzz_targets/nom.rs` et son `[[bin]]` dans `Cargo.toml` ; un essai vérifie qu'ils y sont.
3. Refaire les graines, depuis `fuzz/cibles` : `cargo run --offline --bin graines -- ../graines`.

Un défaut trouvé : entrée réduite dans `cibles/tests/regressions.rs`, avec sa date et sa cause.
