# ADR 0004 — Segmentation FastCDC épinglée pour le catalogue D1 (expérimental)

Date : 2026-12-02 — Statut : accepté (expérimental, hors format V1)

## Contexte

RECHERCHE_V3 §3.2 propose un catalogue de blobs D1, séparé du manifeste V1, pour la réutilisation
d'un cache côté récepteur (branche R9 PHOTON-DELTA). Baseline : chunks fixes de 256 Kio ; variante
FastCDC « moyenne 256 Kio, min 64 Kio, max 1 Mio, paramètres et implémentation épinglés par ADR ».
Toute variation d'algorithme, de table Gear, de normalisation ou de version de bibliothèque
déplace les frontières, donc les `blob_id`, donc invalide les catalogues et caches existants.
Le présent ADR est l'épinglage demandé.

## Décision

Module `crates/content/src/cdc.rs`, marqué **EXPÉRIMENTAL** :

| Paramètre | Valeur épinglée | Source dans le code |
|---|---|---|
| Implémentation | crate `fastcdc` **= 5.0.0** (licence MIT), module `fastcdc::v2020`, type `StreamCDC` | `crates/content/Cargo.toml` (`fastcdc = "=5.0.0"`), `Cargo.lock` |
| Algorithme | FastCDC « 2020 » (Xia et al.) tel qu'implémenté par la crate | `cdc.rs` |
| Taille minimale | 65 536 octets (`MIN_SIZE`) | `cdc.rs` |
| Taille moyenne visée | 262 144 octets (`AVG_SIZE`) | `cdc.rs` |
| Taille maximale | 1 048 576 octets (`MAX_SIZE`) | `cdc.rs` |
| Normalisation | `Normalization::Level1` (`NORMALIZATION`) | `cdc.rs` |
| Graine Gear | 0 = tables Gear par défaut de la crate (`GEAR_SEED`) | `cdc.rs` |

Compléments :
- lecture en flux (`CdcChunker`), mémoire bornée à environ 2 Mio quelle que soit la taille
  (tampon de `max` octets + chunk courant) ;
- `ErrorKind::Interrupted` réessayé (la crate le traite comme fatal) ;
- contrôles défensifs sur chaque chunk rendu par la crate (offset attendu, longueur dans les
  bornes) : un changement de comportement de la crate produit une erreur, pas un catalogue
  incohérent ;
- `build_catalog` produit un catalogue D1 (`crates/content/src/d1.rs`, « format logique de
  laboratoire, pas encore sur le fil ») dont les entrées suivent ces frontières.

## Alternatives examinées

| Option | Statut |
|---|---|
| Chunks fixes de 256 Kio (baseline RECHERCHE_V3) | Conservée : c'est le format V1 et le constructeur D1 par défaut (`CatalogBuilder`, `build_fixed_splits_exactly`). |
| Implémentation FastCDC propre | Rejetée : une implémentation externe publiée réduit le risque d'erreur ; l'épinglage exact suffit à la reproductibilité. |
| `fastcdc::v2016` (article USENIX ATC 2016 cité par RECHERCHE_V3 [V3-S4]) | NON ÉVALUÉ : la variante `v2020` a été retenue sans comparaison mesurée dans le dépôt. |
| Normalisation niveau 2 ou 3, autres bornes | NON ÉVALUÉ. |

## Écarts au DOSSIER / RECHERCHE

- RECHERCHE_V3 cite FastCDC 2016 [V3-S4] ; le code utilise l'algorithme `v2020` de la crate.
  Les bornes min/moyenne/max sont exactement celles de RECHERCHE_V3 §3.2 ; le niveau de
  normalisation (1) n'y est pas spécifié et constitue un choix de cet ADR.
- Le catalogue D1 n'est pas encore authentifié par un engagement du manifeste étendu
  (RECHERCHE_V3 §3.2 « ne pas accepter un catalogue non lié au manifeste ») : aucun chemin produit
  n'accepte de catalogue reçu ; le module n'est appelé que par ses tests.
- Aucun banc Q27 (cache chaud / delta, fixe vs FastCDC) n'a été exécuté : NOT RUN.

## Preuves

- `crates/content/tests/cdc.rs` : `segments_cover_input_within_bounds`,
  `segmentation_is_deterministic_and_reader_independent`, `boundaries_resynchronise_after_insertion`,
  `cdc_catalog_parses_and_matches_file_hash`, `pinned_boundaries_regression`.
- `pinned_boundaries_regression` fige les longueurs de 11 chunks d'un flux pseudo-aléatoire de
  4 Mio. **Ce n'est pas un oracle indépendant** (valeurs relevées sur cette implémentation) : il
  détecte un changement de comportement, il ne prouve pas la conformité à l'article.
- Tests unitaires `empty_and_tiny_inputs`, `interrupted_reads_are_retried` (`cdc.rs`).

## Conséquences

- Toute montée de version de `fastcdc`, tout changement de paramètre ou de table Gear exige un
  nouvel ADR, une nouvelle version de format de catalogue et la mise à jour de
  `pinned_boundaries_regression`.
- `vq-content` dépend inconditionnellement de `fastcdc` : la crate est donc compilée dans
  `vq-ffi` (bibliothèque Android), dans la CLI et dans l'émetteur Windows (via `vq-sched`), bien que le module ne soit appelé par aucun
  chemin produit (voir `docs/SBOM.md`). Une fonctionnalité Cargo optionnelle permettrait de
  l'exclure ; non fait.
- Le format V1 (chunks fixes, Merkle positionnel) n'est pas affecté.
