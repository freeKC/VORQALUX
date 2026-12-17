# ADR 0002 : Codec Reed-Solomon et CRC32C implémentés dans `vq-wire`

Date : 2026-12-02 ; Statut : accepté

## Contexte

Le Wire V1 protège chaque micro-paquet de 60 octets par 36 octets de parité Reed-Solomon :
RS(96,60) systématique raccourci de RS(255,219) sur GF(256), polynôme 0x11d, alpha = 2, racines
alpha^0..alpha^35, coefficients de haut degré d'abord (DOSSIER §5). Le paquet bulk V2 de P1 utilise
deux RS(192,144) (DOSSIER §4.5). Le démodulateur déclare des effacements (octets dont les bits sont
incertains, DOSSIER §4.4) : le décodeur doit donc corriger erreurs ET effacements
(2·erreurs + effacements ≤ n−k). Le DOSSIER §2 demande de « ne pas réinventer SHA-256, CRC32C,
Reed-Solomon, RaptorQ » ; `docs/ARCHITECTURE.md` §2 précise : bibliothèque si elle reproduit les
fixtures octet pour octet, sinon implémentation de référence validée contre l'oracle, choix consigné
par ADR. Le présent ADR est cette consignation.

## Décision

- **Reed-Solomon** : implémentation propre dans `crates/wire/src/rs.rs` (tables GF(256) dans
  `crates/wire/src/gf.rs`), type `RsCodec { n, k, gen }` immuable et partageable, constructeur
  `RsCodec::new(n, k)` (1 ≤ k < n ≤ 255) et deux instances statiques `rs::v1()` = (96, 60) et
  `rs::v2_half()` = (192, 144).
  - Encodage : reste de msg(x)·x^(n−k) par le générateur, identique à `rs_encode` de l'oracle
    Python (le préfixe de 159 zéros du raccourcissement n'a pas d'effet sur les octets émis).
  - Décodage (`decode(&mut codeword, erasures)`) : syndromes, Berlekamp-Massey initialisé par le
    localisateur d'effacements (variante de Blahut), recherche de Chien restreinte aux positions
    réelles du code raccourci, magnitudes de Forney, puis contrôle que le résultat est un mot de
    code. Chemin rapide sans syndromes complets si le mot reçu est déjà valide.
  - Correction **en place et transactionnelle** : le tampon n'est modifié qu'en cas de succès.
  - Aucune panique sur entrée arbitraire : longueurs, positions d'effacement hors du mot et excès
    d'effacements renvoient `RsError` (`CodewordLength`, `ErasureOutOfRange`, `TooManyErasures`,
    `Uncorrectable`…).
  - Le CRC32C du paquet reste obligatoire au-dessus : un décodeur à distance bornée peut, au-delà
    de sa capacité, rendre un autre mot de code valide (mauvaise correction) ; c'est le CRC qui le
    refuse (`PacketV1::from_wire` = RS puis CRC).
- **CRC32C** : implémentation table par octet calculée à la compilation (`crates/wire/src/crc.rs`,
  forme réfléchie 0x82f63b78, init/xorout 0xffffffff), messages ≤ 300 octets.
- La crate `reed-solomon` 0.2.1 (MIT) est conservée **en dépendance de développement uniquement**,
  comme oracle différentiel (`crates/wire/Cargo.toml`, section `[dev-dependencies]`).

## Alternatives examinées

| Option | Raison du rejet (d'après `rs.rs` et `crc.rs`) |
|---|---|
| Crate `reed-solomon` 0.2.1 en production | Reproduit les fixtures et gère les effacements, mais panique sur une position d'effacement hors du mot, prend des positions `u8`, renvoie un nouveau tampon au lieu de corriger en place, copie des polynômes de taille fixe à chaque opération, édition 2015 et plus maintenue. |
| Crate `crc32c` | Code `unsafe` (intrinsèques SIMD) et script de build pour un gain inutile sur des messages de ≤ 300 octets. |
| Autres crates RS (non évaluées ici) | NON ÉVALUÉ dans le dépôt : aucune trace d'évaluation d'une autre crate RS GF(256) avec effacements. |

## Écarts au DOSSIER

- Écart assumé à la lettre du DOSSIER §2 (« ne pas réinventer […] Reed-Solomon, CRC32C ») : le
  codage est réimplémenté, mais il n'est **pas** inventé (algorithmes classiques documentés).
  L'encodage est validé contre deux références (`rs_encode`/`syndromes` de l'oracle Python du
  kit, crate `reed-solomon`) ; le décodage (erreurs + effacements) n'est comparé qu'à la crate
  `reed-solomon` (`crates/wire/tests/rs_differential.rs`, `reference_decode`) et aux critères
  T02 : l'oracle Python du kit (`reference_vectors.py`) ne contient pas de décodeur RS, alors que
  le DOSSIER §12 prévoit que « l'agent complète encodeur/décodeur RS de référence ». RS n'est pas une
  primitive cryptographique.
- Aucun écart de format : les octets émis sont ceux des fixtures `docs/spec/fixtures/v1.json`.

## Preuves

- Concordance oracle : `crates/wire/tests/fixtures.rs` (`crc32c_vector`, `v1_packets_match_fixture`,
  `bulk_v2_layout_follows_dossier`) ; `python reference_vectors.py --check` → « PASS: CRC32C, RS
  encode/syndromes, manifest, Merkle proofs, all 16 Haar states; fixture bytes match. » (exécuté le
  2026-12-02 pour ce document).
- Capacité T02 : `crates/wire/tests/rs_t02.rs` (`eighteen_errors_are_corrected`,
  `thirty_six_erasures_are_corrected`, `every_mixed_combination_within_capacity_is_corrected`,
  `beyond_capacity_never_yields_a_wrong_packet`, `forced_rs_miscorrection_is_caught_by_crc`,
  `erasure_lists_are_validated`, `bulk_v2_corrects_each_half_independently`…).
- Différentiel : `crates/wire/tests/rs_differential.rs` (`encoders_agree`,
  `decoders_agree_inside_the_decoding_radius`).
- Robustesse : `crates/wire/tests/properties.rs` (`parsers_never_panic_on_arbitrary_input`,
  `any_single_byte_mutation_is_rejected`).

## Conséquences

- Le dépôt porte la maintenance d'environ 390 lignes hors tests dans `rs.rs` (452 lignes au
  total, module de tests à partir de la l. 393), plus `gf.rs` (133 lignes) et `crc.rs`
  (72 lignes) (`wc -l`) ; toute
  modification doit rejouer `cargo test -p vq-wire` (fixtures, T02, différentiel).
- Le décodeur accepte n'importe quel (n, k) ≤ 255 : P1 et des profils futurs réutilisent le même
  code sans dépendance supplémentaire.
- Aucune dépendance Reed-Solomon ni CRC32C dans les binaires livrés (APK, EXE, CLI) ; seule
  `crc32fast` 1.5.6 (CRC-32 IEEE de PNG/zlib, via `flate2` ← `png`) y figure
  (`cargo tree --locked -p <produit> -e normal -i crc32fast` ; `docs/SBOM.md`, Annexe A).
  `reed-solomon` n'apparaît que dans les tests.
- Les débits RS cités dans `research/reports/M2_synthetic.md` (« Micro-mesures ») et
  `research/reports/M3_ffi_arm.md` §5.1 sont ceux de ces rapports ; ils n'ont pas été remesurés pour
  cet ADR.
