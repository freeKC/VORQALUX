# VORQALUX : Matrice de qualification

> Chemins mis à jour au rangement du dépôt du 2026-12-17 ; les commits et les numéros de ligne
> cités valent pour l'arborescence de leur époque (matrice et rapports sous `docs/`, labo à la
> racine).

Date : 2026-12-02. Exécutions de cette matrice faites sur le code du commit `830d937` (arbre de
travail sans modification suivie au moment des exécutions, hors `crates/sim/examples/prediction/`
non suivi). Révision du même jour : HEAD = `8fc08a8` ; code, binaires livrés et `Cargo.lock`
identiques à `830d937` (`git diff --stat 830d937 HEAD -- crates apps releases tools Cargo.toml
Cargo.lock` vide) ; `1fcacce`, `303fae6` et `8fc08a8` n'ajoutent que `STATUS.md` et les rapports
`research/reports/M3_physique_essai1.md`, `M3_physique_essai2.md` (+ `research/reports/data/`,
`research/reports/img/`). Les numéros de ligne cités renvoient aux fichiers de ce commit. Les
modifications non validées présentes dans l'arbre de travail au moment de cette révision
(`git diff --stat -- crates apps releases tools` : 13 fichiers, dont
`crates/ffi/src/session/trace.rs`, `telemetry.rs`, `crates/sched/src/policy.rs` ; travaux
d'autres agents, postérieurs aux exécutions) ne sont pas couvertes par cette matrice.
Sources des exigences : `BENCHMARK.md` (Q01–Q20, protocole commun, analyse),
`QUALIFICATION_V3.md` (Q21–Q36, matrice matérielle, traces, livraison), `DOSSIER.md` §12
(T01–T14 et banc comparatif).

## Règles de lecture

- **Statuts** : PASS (critère entièrement couvert par une preuve vérifiable, dans la nature
  indiquée) ; PARTIEL (une partie du critère est prouvée, le reste est NOT RUN ou non implémenté :
  la colonne « Manque » le dit) ; FAIL (critère exécuté et non satisfait) ; NOT RUN (aucune
  exécution valant preuve).
- **Nature de la preuve** : *unitaire* (test automatique sans canal), *logique* (transport de
  paquets sans optique, pertes modélisées), *simulation* (canal optique synthétique `vq-sim`,
  préréglages non calibrés sur un matériel), *matériel* (appareil réel ; précisé : écran seul,
  calcul ARM, émulateur, écran filmé…). Une simulation n'est jamais une mesure physique.
- **Deux transferts physiques écran → caméra** ont été exécutés le 2026-12-02 avec les binaires
  0.1.0 (un téléphone, l'écran interne avec HDR actif, téléphone tenu à la main, une exécution par
  configuration) : 1 Mio (`rep/M3_physique_essai1.md`) et 4 Mio avec arrêt forcé puis reprise
  (`rep/M3_physique_essai2.md`), SHA-256 identiques. Ce sont des faits rapportés par ces
  rapports, non réexécutés pour cette matrice. Aucun autre essai physique (100 Mio, endurance,
  écran externe, HDR désactivé, 5 répétitions) n'a été exécuté : NOT RUN. Un seul téléphone
  (Galaxy S24+), aucune paire de lunettes, aucun encodeur AV2 : les critères correspondants sont
  NOT RUN.
- **Répétitions** : BENCHMARK (« Mesure et protocole commun », « Analyse ») et QUALIFICATION_V3
  (en-tête) imposent 5 répétitions physiques par configuration et 100 graines appariées pour les
  simulations de tail : aucune ligne matérielle ne peut être PASS sur une exécution unique.
- Le test logique de 100 Gio est **en cours** sur un serveur distant, sans résultat à cette date :
  NOT RUN.
- Un PASS signifie « le critère tel qu'il est écrit est couvert dans la nature indiquée » ; il ne
  vaut jamais revendication de débit réel (QUALIFICATION_V3, en-tête).

## Exécutions faites pour cette matrice

| Commande (Git Bash, racine du dépôt, après `source tools/env.sh`) | Résultat |
|---|---|
| `cargo test --locked --workspace --exclude vorqalux-tx --no-fail-fast` (17 h 17 → 17 h 20) | 401 réussis, 0 échec, 12 ignorés (somme des lignes `test result`) |
| `cargo test --locked --workspace --exclude vorqalux-tx` (exécution précédente, 17 h 14) | arrêt au premier binaire en échec : `vq-ffi` `session_e2e::full_transfer_padded_stride_typical_channel_exact_sha` FAILED (25 092 paquets ingérés contre 25 164 valides) |
| `cargo test --locked -p vq-ffi --test session_e2e full_transfer_padded_stride` ×3 | 3 × ok → test **instable** : 1 échec sur 5 exécutions (échec à 17 h 14 ; réussite dans l'exécution complète de 17 h 17 ; 3 réussites isolées), voir « Problèmes ouverts » |
| `cargo test --locked --workspace --exclude vorqalux-tx -- --list --ignored` | 12 tests ignorés : `logical_stops_on_sparse_100_gib_plus_one`, `t05_full_hd_four_chunks`, `t07_with_10_percent_loss`, `t08_full_campaign_writes_report`, `t09_logical_volume_with_10_percent_loss`, `t14_corrupted_block_heavy_attack`, `prepare_large_synthetic_file`, `failure_rate_k1026`, `failure_rate_long_campaign`, `volume_1_gib_with_10_percent_loss`, `burst_losses_p0_vs_interleaved`, `rs_decode_throughput` ; **non exécutés ici** |
| `python -B reference_vectors.py --check` | PASS: CRC32C, RS encode/syndromes, manifest, Merkle proofs, all 16 Haar states; fixture bytes match. |
| `python -B research_vectors.py --check` | PASS: E3 mapping, XOR recovery, CRC corruption, 65536 Haar states, ideal probability fixtures. |
| `python -B v3_vectors.py --check` | PASS: D1 catalog, duplicate blob identity, empty/truncated/invalid catalog, XOR product 2D and 3D, corrupted syndrome, incomplete rectangle |
| `sha256sum -c SHA256SUMS.txt` | 15/15 OK (kit intact) |
| Révision : `python -I` (script de contrôle hors dépôt) sur `rep/data/m3_essai2_trace_avant_arret.jsonl` et `m3_essai2_trace_apres_reprise.jsonl` | 474 et 1 475 lignes ; les 22 champs minimaux BENCHMARK et les 24 champs V3 présents sur chaque ligne ; `git_commit` = null partout ; événements 2 `pause`, 2 `resume`, 1 `complete` (statut PASS) dans la seconde trace |

Non exécuté ici : les tests de `vorqalux-tx` (ses tests d'intégration lancent le binaire, dont
`send`), tous les tests `#[ignore]`, l'APK (Gradle `testDebugUnitTest`), tout essai matériel
(les essais physiques 1 et 2 ont été faits par l'orchestrateur avec l'utilisateur, hors de cette
matrice). Le dernier `cargo test --workspace` complet connu (communiqué par l'orchestrateur, non
réexécuté ici) : 422 réussis, 0 échec, 13 ignorés.

Abréviations de chemins : `wire/` = `crates/wire/tests/`, `rx/` = `crates/rx/tests/`,
`sched/` = `crates/sched/tests/`, `phy/` = `crates/phy/tests/`, `content/` =
`crates/content/tests/`, `fountain/` = `crates/fountain/tests/`, `ffi/` = `crates/ffi/tests/`,
`cli/` = `apps/cli/tests/`, `rep/` = `research/reports/`.

## 1. BENCHMARK.md : Q01 à Q20 et protocole commun

| ID | Intitulé | Statut | Nature | Preuve | Manque / raison |
|---|---|---|---|---|---|
| Q01 | Oracles wire V1 / E3 | PASS | unitaire | `wire/fixtures.rs` (`crc32c_vector`, `manifest_matches_fixture`, `v1_packets_match_fixture`, `e3_packets_match_research_fixture`, `formats_never_accept_each_other`) ; `wire/properties.rs::any_single_byte_mutation_is_rejected` ; oracles Python `reference_vectors.py`, `research_vectors.py` (PASS ci-dessus) | - |
| Q02 | RaptorQ RFC 6330 | PARTIEL | unitaire | `fountain/conformance.rs` (`extended_k_follows_rfc_table_2`, `identical_to_raptorq_high_level_encoder`, `raptorq_high_level_decoder_accepts_our_symbols`, `repair_only_decode_validates_esi_to_isi_mapping`) ; `fountain/roundtrip.rs` (`random_losses_protocol_records`, `very_high_repair_esis`, `esi_domain_is_enforced`, `symbol_panics_beyond_24_bits`, `esis_between_k_and_k_prime_are_repair_symbols`) | Interopérabilité avec une implémentation RFC 6330 **indépendante** de la crate `raptorq` : NOT RUN (les tests comparent l'adaptateur à la même crate). `failure_rate_k1026`, `failure_rate_long_campaign` ignorés, non exécutés. |
| Q03 | Vide, 1 o, 255/256/257, chunk ±1 | PASS | logique | `rx/transfer.rs` (`v1_sizes_small` : 0, 1, 255, 256, 257 ; `v1_sizes_chunk_boundary` : 262 143, 262 144, 262 145 ; `empty_file_needs_proof_and_sha`) ; `content/fixtures.rs` (`v1_empty_manifest_sha_and_root`) ; `rx/adversarial.rs::excessive_size_is_refused_before_any_allocation` | - |
| Q04 | Journal crash | PARTIEL | logique | `rx/resume.rs` (`t07_crash_truncation_at_15_60_95_percent`, `final_sha_mismatch_reverifies_and_revokes_bad_chunk`) ; `cli/t07_resume.rs` (arrêt par `std::process::abort` et `Child::kill`) ; `crates/rx/src/tests.rs::failed_batch_fsync_does_not_double_count_symbol` ; `rep/M2_synthetic.md` §T07 | Arrêt brutal du processus et queues déchirées couverts ; coupure d'alimentation réelle (cache disque non vidé entre `append`, `fsync` et commit) : NOT RUN. |
| Q05 | Transport 1/10/100 Gio logique | PARTIEL | logique | `rep/T09_logical_1GiB.md` (PASS, SHA identique, pic RSS 27,7 Mio d'après le rapport) ; `rep/T09_logical_10GiB.md` (PASS, pic RSS 29,5 Mio d'après le rapport) ; commandes (non réexécutées ici) : 1 Gio `cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture` ; 10 Gio `VQ_T09_GIB=10 cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture` | 100 Gio : en cours sur serveur, aucun résultat → NOT RUN. E/S (octets lus/écrits, nombre de fsync) non rapportées dans T09 1 Gio / 10 Gio : NOT RUN ; espace temporaire maximal seulement approché pour 10 Gio (« jusqu'à environ 9 Gio » de segments, observation notée dans le rapport), absent pour 1 Gio. |
| Q06 | P0 géométrie, pilote, gamma | PARTIEL | unitaire + simulation + matériel (écran seul ; caméra réelle, une exécution) | `phy/oracle_p0.rs` (`canvas_matches_python_oracle`, `marker_corners_match_opencv_detection`) ; `phy/demod_t04.rs` ; `phy/demod_channel.rs` (14 tests, canal `vq-sim`) ; auto-test GDI 72/72 paquets, 0 écart (`rep/M3_desktop.md` §4, §8) ; réception réelle par caméra, quatre voies, RS/CRC par voie dans les traces de l'essai 2 (`rep/M3_physique_essai2.md` : échecs RS par paquet 1,2 % B, 6,8 % H, 5,1 % V, 3,5 % D avant l'arrêt ; jusqu'à 100 % de paquets valides téléphone immobile, HDR actif ; `rep/data/m3_essai2_trace_*.jsonl`) | Corpus de captures caméra enregistré et rejouable : NOT RUN (les essais physiques n'ont pas conservé les images). Gamma/LUT mesurée écran → capteur et essai HDR désactivé : NOT RUN. |
| Q07 | Haar récursif | PARTIEL | unitaire + simulation | `crates/phy/src/haar.rs` (`sixteen_states_match_v1_fixture`, `recursive_65536_states`) ; `research_vectors.py` (65 536 états, PASS) ; non-régression de B en simulation, un seul couple de graines (`rep/M2_synthetic.md` §T05) | « Mesure B actif sous couches fines » : aucune mesure physique ; couches fines P1 non décodées (ADR 0006) → NOT RUN. |
| Q08 | Phases indépendantes | PASS | logique | `rep/T08_logical.md` (20 offsets, pertes 10/30 % et rafales, 120/120 runs terminés, médiane et p95) ; `cli/t08_async.rs::t08_reduced_three_offsets_10_percent` (exécuté ici) | Campagne complète `t08_full_campaign_writes_report` non rejouée ici (voir ADR 0007 : persistance des fragments). |
| Q09 | Couverture par voie | PASS | logique + simulation | `sched/coverage.rs` (`each_lane_alone_covers_everything_in_one_cycle`, `manifest_complete_within_128_slots_from_any_entry`) ; `cli/t05_optical.rs::t05_lane_b_alone_reconstructs_file` ; `sched/end_to_end.rs` (`e2e_lane_b_*`, `e2e_four_lanes_*`) | H, V, D seules : couverture prouvée au niveau de l'ordonnanceur seulement (aucun fichier reconstruit de bout en bout par une seule voie de détail ; reconstruction complète faite pour B seule et pour les quatre voies ensemble). |
| Q10 | Windows TX / Android RX physique | PARTIEL | matériel (écran filmé par le S24+, une exécution) | `rep/M3_physique_essai1.md` (1 Mio, SHA-256 identique sur le PC, le téléphone et après rapatriement ; UI réelle par captures adb `rep/img/m3_physique_essai1_e1_3.jpg`, `_e1_5.jpg`) ; `rep/M3_physique_essai2.md` (4 Mio, SHA identique, écran « Fichier vérifié » et copie exportée relue) | 100 Mio physique : NOT RUN. Une seule exécution par taille, HDR actif, téléphone à main levée ; 5 répétitions (QUALIFICATION_V3, en-tête) : NOT RUN. |
| Q11 | Reprise physique 15/60/95 % | PARTIEL | matériel (écran filmé, une exécution) | `rep/M3_physique_essai2.md` (`am force-stop` à 43,8 %, 7/16 chunks conservés à la relance, « Repris du disque : 1,75 Mio », même manifeste, SHA-256 identique) | Interruptions à 15, 60 et 95 % : NOT RUN (une seule interruption, à ≈ 44 %). Pause et écran éteint (protocole `rep/M3_android.md` §8.3) : NOT RUN. |
| Q12 | Deux récepteurs | NOT RUN | - | - | Un seul téléphone : deux récepteurs simultanés impossibles. |
| Q13 | Baselines (QR, libcimbar…) | NOT RUN | - | - | Aucune baseline exécutée. |
| Q14 | R1 | PARTIEL | unitaire + logique | ADR 0005 ; `sched/r1s.rs` (oracle, bijection, état) ; `sched/end_to_end.rs::experimental_policies_end_to_end` | Gain en uniques/s, doublons, coût CPU/journal comparés à P0 à budget égal : NOT RUN. `burst_losses_p0_vs_interleaved` ignoré, non exécuté. |
| Q15 | R2 (100 graines, tail) | NOT RUN | - | Format E3 seulement (`crates/wire/src/e3.rs`, fixture) | Code extérieur R2 non implémenté. |
| Q16 | R3 rejet global vs tuiles/effacements | NOT RUN | - | - | Aucune comparaison exécutée. |
| Q17 | R4 adaptation RX seule | NOT RUN | - | `rep/M3_android.md` §7 : boucle adaptative non implémentée | Non implémenté. |
| Q18 | Limites et hostile | PARTIEL | unitaire + logique | `wire/properties.rs` (`parsers_never_panic_on_arbitrary_input`) ; `rx/adversarial.rs` (13 tests : faux manifestes, racine menteuse, taille excessive, nom hostile, collision CRC) ; `crates/rx/src/tests.rs::simulated_tag_collision_suspends_sessions` ; `rx/bounds.rs::disk_cap_reclaims_dead_records_then_reports_low_storage` ; `rx/robustness.rs` ; `cli/t14_adversarial.rs` | « Fuzz » limité à des mutations pseudo-aléatoires seedées : aucune campagne de fuzzing guidé par couverture (cargo-fuzz) : NOT RUN. Disque plein réel : simulé par injection d'échec d'écriture seulement. |
| Q19 | Endurance 30 min, ≥ 1 Gio physique | NOT RUN | - | - | Seuls 1 Mio et 4 Mio physiques (≈ 1,5 min et ≈ 6 min, `rep/M3_physique_essai1.md`, `_essai2.md`) ; aucune session ≥ 30 min ni ≥ 1 Gio physique ; température relevée seulement en passant (batterie 29,0 → 36,6 °C, essai 1). |
| Q20 | Zéro retour | PARTIEL | unitaire + matériel (émulateur) | `cli/t06_no_network.rs` (arbre de dépendances, aucun `std::net`, manifeste Android) ; `rep/M3_android.md` §5 (`checkDebugApkPolicy`, essai négatif INTERNET, `aapt2 dump permissions`) ; `docs/SBOM.md` (aucune importation `ws2_32.dll` dans `vorqalux-tx.exe`, aucun symbole réseau importé par `libvq_ffi.so` arm64) | Essai radios désactivées : NOT RUN. |
| PROTO | Protocole commun et analyse (BENCHMARK) | PARTIEL | matériel (deux essais isolés) + logique | Essais 1 et 2 : commit `830d937` des binaires, profil, écran (3200×2000, 119,99988 Hz, HDR actif), capture 1920×1080 à 30 i/s, taille et SHA attendus consignés ; exposition automatique ≈ 20 ms relevée dans la trace de l'essai 2 ; données incompressibles (fichiers aléatoires) ; T08 : médiane et p95 sur 120 runs logiques | Une exécution par essai physique, aucun ordre randomisé, ni médiane, ni dispersion, ni p95 physiques ; ZIP réel non essayé ; ISO, distance, angle, lumière ambiante, support : non consignés ; débit utile temps actif / temps mur partiel (durée exacte de l'essai 1 inconnue, trace désactivée) ; E/S et espace temporaire non mesurés sur matériel ; 100 graines appariées pour les simulations de tail : NOT RUN. |

## 2. QUALIFICATION_V3.md : Q21 à Q36

| ID | Intitulé | Statut | Nature | Preuve | Manque / raison |
|---|---|---|---|---|---|
| Q21 | Identités et D1 | PARTIEL | unitaire | `v3_vectors.py` (PASS ci-dessus) ; `content/fixtures.rs` (`research_v3_catalog_vectors`, `research_v3_empty_catalog`, `research_v3_rejections` : troncatures, octets en trop, magic, offset incohérent ; `every_single_byte_mutation_and_truncation_is_handled`, `builder_rejects_empty_chunk`) ; `crates/content/src/d1.rs` (parseur en flux) | Faux blob (contenu ne correspondant pas à son `blob_id`), rehash et cache absent : aucun cache ni vérification de blob implémentés → NOT RUN. |
| Q22 | Cache durable | NOT RUN | - | - | Aucun cache de blobs (CAS) implémenté ; la durabilité du magasin de session relève de Q04. |
| Q23 | D1 → V1 | NOT RUN | - | - | Réemploi d'un blob connu dans un manifeste V1 non implémenté. |
| Q24 | Code produit | PARTIEL | unitaire | XOR 2D/3D : oracle Python `v3_vectors.py` (PASS) ; RS réel : `wire/rs_t02.rs`, `wire/rs_differential.rs` | Code produit non implémenté en Rust ; effacements structurés, rectangles irrécupérables côté produit, comparaison FEC1D entrelacé à budget égal : NOT RUN. |
| Q25 | Pollution des réparations | PARTIEL | unitaire | `rx/adversarial.rs` (`corrupted_source_with_valid_crc_is_rejected_by_merkle_and_recovered`, `quarantine_then_recovery_with_more_symbols`, `crc_colliding_forgery_is_a_conflict_not_a_duplicate`) ; `cli/t14_adversarial.rs::t14_corrupted_block_with_valid_crc_is_caught_by_merkle` | Réparations extérieures (R2) et provenance : non implémentées → NOT RUN. |
| Q26 | Tail sans retour (R8) | NOT RUN | - | - | Non implémenté. |
| Q27 | Cache chaud / delta | NOT RUN | - | Module FastCDC seul (ADR 0004, `crates/content/src/cdc.rs`, tests `content/cdc.rs`) | Aucun banc fixe vs FastCDC, aucun RX chaud. |
| Q28 | Preuves | PARTIEL | unitaire | Rejet de preuve Merkle : `rx/adversarial.rs::lying_merkle_root_never_produces_a_final_file`, `content/records.rs::corpus_roundtrip_and_tampering`, `cli/t14_adversarial.rs::t14_fake_manifest_wrong_root_never_verifies` | Multiproof et comparaison taille/CPU/RAM : NOT RUN (non implémentés) ; KZG : sans objet (non implémenté, exigé « si implémenté ») ; pollution des preuves et « pas de preuve XOR faussement validée » : NOT RUN (code produit absent en Rust, voir Q24). |
| Q29 | Abstraction acquisition | PARTIEL | unitaire + matériel (émulateur, calcul ARM, caméra réelle du S24+) | `crates/phy/src/frame.rs` et `frame/replay.rs` (tests `strides_and_samples`, `missing_metadata_is_none`, `rejects_inconsistent_and_non_gray`…) ; `phy/demod_channel.rs::row_stride_rotation_crop_and_pixel_stride` ; `ffi/session_e2e.rs::rotation_90_matches_unrotated_capture` ; rejeu PNG sur S24+ (`rep/M3_ffi_arm.md` §5.2) ; `Camera2Source` sur émulateur (`rep/M3_android.md` §6, APK précédente) ; `Camera2Source` sur le S24+ réel (essais 1 et 2 ; trace de l'essai 2 : `dropped_frames` 0, `drop_reasons.timestamp_gaps` 72, événements pause/resume) | Même corpus via `ReplaySource` et `Camera2Source` : NOT RUN ; source changée sur appareil : NOT RUN ; pertes d'images caméra seulement comptées (`timestamp_gaps` 72 dans l'essai 2), pas provoquées ni testées. |
| Q30 | Compression vidéo | NOT RUN | - | - | Aucun essai codec ; AV2 absent. |
| Q31 | Mouvement et visibilité | NOT RUN | - | Simulations (`crates/sim/tests/impairments.rs::hand_motion_blurs_and_skews_under_rolling_shutter`, `phy/demod_channel.rs::occlusion_and_partial_view`) qui ne valent pas le critère physique ; observations physiques isolées dans `rep/M3_physique_essai2.md` (verrouillage après 4,35 s, relock 276 ms, 20 à 30 % d'échecs de paquets pendant 80 s en tenue à la main puis 0 à 5 % téléphone stable) qui ne couvrent pas le protocole Q31 | 20 phases, surfaces visibles de 10 à 80 %, angles : aucun essai. |
| Q32 | Lunettes | NOT RUN | - | - | Aucun appareil. |
| Q33 | Zéro retour (strict) | PARTIEL | unitaire + build | APK sans INTERNET : `rep/M3_android.md` §5 et addendum (politique APK OK sur l'APK livrée) ; `apps/android/app/src/main/AndroidManifest.xml` (seule permission CAMERA) ; `cli/t06_no_network.rs` | Radios désactivées et TX isolé pendant un transfert : NOT RUN. Mode compagnon : sans objet (non approuvé, non implémenté). |
| Q34 | Multi-RX | NOT RUN | - | - | Un seul téléphone ; transferts physiques mono-récepteur seulement (essais 1 et 2). |
| Q35 | Co-optimisation, ablations | NOT RUN | - | - | Aucune campagne d'ablation à budgets égaux. |
| Q36 | Confort et confidentialité | PARTIEL | matériel (écran seul, émulateur, S24+) | Arrêt par Échap et pause observés (`rep/M3_desktop.md` §6) ; essais 1 et 2 arrêtés avant la durée demandée (87,6 s sur 300 s ; 374,6 s sur 600 s), avec un bilan écrit (`rep/data/m3_essai1_tx.json`, `m3_essai2_tx.json` : `phase` = `Ended`, `error` = null ; Échap pour l'essai 1 d'après son rapport, moyen d'arrêt de l'essai 2 non consigné) ; avertissement de scintillement (PC et Android) ; caméra relâchée en pause et en arrière-plan (`dumpsys media.camera`, `rep/M3_android.md` §6, émulateur, APK précédente) ; traces JSONL opt-in sans chemin ni nom (`ffi/session_e2e.rs::trace_jsonl_has_minimal_fields_and_material_source`) | Libération de la caméra en pause et en arrière-plan sur téléphone réel : non vérifiée (preuve `dumpsys` sur émulateur seulement, APK précédente) ; pause/reprise exercées sur le S24+ (trace de l'essai 2) ; scintillement mesuré : NOT RUN. Arrêt immédiat : signalement par l'utilisateur, le 2026-12-02, d'une fenêtre qui ne se ferme pas, non élucidé (voir « Problèmes ouverts » et ADR 0009). |

## 3. QUALIFICATION_V3.md : matrice matérielle, traces, livraison

| ID | Intitulé | Statut | Nature | Preuve | Manque / raison |
|---|---|---|---|---|---|
| MAT-PC | PC TX (1080p60 puis 120 Hz/4K) | PARTIEL | matériel (écran seul ; écran filmé pendant les essais 1 et 2) | `rep/M3_desktop.md` §3–§5 : écrans 3200×2000 à 119,99988 Hz (HDR actif) et 1920×1080 à 74,973 Hz, cadence, retards, CPU ; cadence pendant une réception réelle : `rep/M3_physique_essai1.md` (10 503 présentations, 119,929 Hz, 6 en retard, p99 8,58 ms, CPU 9,9 %) et `rep/M3_physique_essai2.md` (119,1 Hz, 163 en retard, intervalle max 115 ms, compilations en parallèle) | 60 Hz : NOT RUN (aucun écran à 60 Hz) ; VRR non vérifiée ; PWM, temps de réponse des pixels, taille projetée : NOT RUN ; essais physiques faits HDR actif, SDR non essayé en réception. |
| MAT-ANDROID | Android RX | PARTIEL | matériel réel (S24+, caméra arrière 1920×1080 à 30 i/s) + calcul ARM + émulateur | `rep/M3_ffi_arm.md` §5 (S24+ : démodulation de rendus PNG, RSS, température batterie) ; `rep/M3_android.md` §6 (émulateur) ; APK livrée (`69fd3aea…`) utilisée sur le S24+ : `rep/M3_physique_essai1.md` (batterie 29,0 → 36,6 °C), `rep/M3_physique_essai2.md` et `rep/data/m3_essai2_trace_*.jsonl` (exposition automatique 19 990 000 ns sur toutes les lignes renseignées sauf 2 lignes à 9 995 000 ns au début de la première trace ; événement `complete` : `fps_effective` 30,15, ROI 1920×1080, `readout_skew_ns` 6 540 750, `rss_bytes` 262 582 272) | Focus et capteur non consignés ; 60 i/s et 4K non essayés ; une seule configuration d'essai. |
| MAT-WEAR-S | Wearable RX strict | NOT RUN | - | - | Aucun appareil. |
| MAT-WEAR-C | Wearable compagnon | NOT RUN | - | - | Aucun appareil ; mode non approuvé. |
| MAT-REPLAY | Replay PNG + vidéo | PARTIEL | unitaire + matériel (calcul ARM) | `ReplaySource` (tests de `crates/phy/src/frame/replay.rs`) ; `cli/cli_commands.rs::export_then_decode_frames_reconstructs_file` (PC) ; `vorqalux decode-frames` sur S24+ (`rep/M3_ffi_arm.md` §5.2, SHA exact) | Vidéo décodée, seek, codecs, frame loss : NOT RUN. |
| TRACE-V2 | Traces JSONL minimales (BENCHMARK) | PASS | unitaire | `ffi/session_e2e.rs::trace_jsonl_has_minimal_fields_and_material_source` (22 champs, `source = materiel`, événements start/lock/progress/pause/resume) ; `cli/cli_commands.rs::sim_binary_with_conforming_jsonl_trace` | Traces physiques présentes (`rep/data/m3_essai2_trace_*.jsonl`, 22 champs présents sur chaque ligne) ; `git_commit` = null dans l'APK livrée (variable `VORQALUX_GIT_COMMIT` absente à la construction, `option_env!` dans `crates/ffi/src/session/trace.rs` l. 20) : rattachement au commit non satisfait sur matériel. |
| TRACE-V3 | Champs de trace V3 (source_kind, clock_id…) | PARTIEL | lecture de code + matériel (traces de l'essai 2) | `crates/ffi/src/session/trace.rs` l. 64–87 (24 champs : `source_kind`, `source_id`, `clock_id`, `codec_hint`, `actual_pixel_format`, `exposure_ns`, `readout_skew_ns`, `roi_width`, `roi_height`, `estimated_cell_pitch`, `active_lanes`, `time_to_lock_ms`, `time_to_relock_ms`, `recovered_tile_count`, `cache_verified_bytes`, `optical_verified_bytes`, `catalog_bytes`, `repair_degree`, `repair_io_bytes`, `rank_proxy`, `energy_joules`, `fec_profile`, `mode`, `drop_reasons`) ; présents sur chaque ligne de `rep/data/m3_essai2_trace_*.jsonl` (matériel réel) | Aucun test automatique ne vérifie les champs V3 ; toujours null sur matériel : `source_id`, `clock_id`, `actual_pixel_format`, `catalog_bytes`, `repair_degree`, `repair_io_bytes`, `rank_proxy`, `energy_joules` ; présentation séparée des débits apparent/optique/mural non vérifiée (seul l'essai 2 montre `cache_verified_bytes` 1 835 008 distinct de `optical_verified_bytes` 2 359 296). |
| LIV-BIN | EXE Windows et APK arm64 livrés | PASS | build | `releases/tx-windows/0.1.0/vorqalux-tx.exe` (SHA-256 recalculé ici = `15c93805…fd8f26`, égal à `SHA256SUMS.txt`) ; `releases/rx-android/0.1.0/vorqalux-receiver-0.1.0-debug.apk` (`SHA256SUMS.txt` : `69fd3aea…e741e`) ; README de chaque paquet | Signature de production : sans objet (APK debug). |
| LIV-PHYS | 1 Mio puis 100 Mio physique, coupure/reprise, SHA | PARTIEL | matériel réel (S24+ tenu à la main, écran interne 120 Hz HDR actif) | `rep/M3_physique_essai1.md` (1 Mio, SHA-256 `2c06bc94…d9d762` identique) ; `rep/M3_physique_essai2.md` (4 Mio, arrêt forcé à 43,8 % puis reprise, SHA-256 `8b0f152f…cc22` identique, traces `rep/data/m3_essai2_trace_*.jsonl`) | 100 Mio : NOT RUN ; coupure/reprise faite sur 4 Mio et non sur 1 Mio ; n = 1 par essai, aucune répétition. |
| LIV-CLAIMS | Aucune revendication « gigaoctets », « lunettes », « rupture » | PASS | recherche par motifs | `grep -rniE "gigaoctet\|lunettes compatibles\|compatible.{0,20}lunettes\|rupture\|disrupt\|plusieurs Go"` sur `research/reports`, `docs/ARCHITECTURE.md`, `releases/*/*/README.md`, `apps/android/app/src`, `apps/desktop/src`, `apps/cli/src` : aucune occurrence, y compris dans les rapports physiques (rc = 1). Seuls des fichiers du kit, en lecture seule, emploient ces termes : `README_AGENT*.md`, `DOSSIER.md`, `QUALIFICATION_V3.md`, `RECHERCHE_V2.md`, `RECHERCHE_V3.md` (`grep -rliE "gigaoctet\|lunettes compatibles\|rupture\|disrupt" --include=*.md .`, qui trouve aussi la présente matrice, citant les motifs) | Portée limitée à ces motifs et ces chemins. |

## 4. DOSSIER.md §12 : T01 à T14

| ID | Intitulé | Statut | Nature | Preuve | Manque / raison |
|---|---|---|---|---|---|
| T01 | Wire Rust = Python ; parser sans panique | PASS | unitaire | `wire/fixtures.rs`, `wire/properties.rs` ; 3 oracles Python PASS ; `rep/M2_synthetic.md` (tableau) | Fuzzing guidé par couverture non fait (voir Q18). |
| T02 | RS : 18 erreurs, 36 effacements, jamais de CRC invalide accepté | PASS | unitaire | `wire/rs_t02.rs` (10 tests), `wire/rs_differential.rs` ; ADR 0002 | - |
| T03 | Haar : 16 combinaisons, moyenne exacte | PASS | unitaire | `crates/phy/src/haar.rs` (`sixteen_states_match_v1_fixture`, `recursive_65536_states`, `inactive_lanes_are_neutral`) ; `reference_vectors.py` PASS | - |
| T04 | Projection : motifs localisés, 4 voies, image synthétique sans bruit | PASS | simulation | `phy/demod_t04.rs` (`t04_integer_scale_identity_decodes_72_of_72`, `t04_perspective_decodes_72_of_72`, `t04_four_rotations_orientation_and_72_of_72`) | - |
| T05 | Dégradé : B seul termine sur corpus simulé | PASS | simulation | `cli/t05_optical.rs` (3 tests exécutés ici) ; variante 1080p `t05_full_hd_four_chunks` (ignorée ici) : `rep/M2_synthetic.md` §T05 | - |
| T06 | Sans ACK : aucun socket / INTERNET ; émetteur hors réseau | PARTIEL | unitaire + build | `cli/t06_no_network.rs` (4 tests) ; `rep/M3_android.md` §5 ; `docs/SBOM.md` | Session avec émetteur déconnecté de tout réseau : NOT RUN. |
| T07 | Reprise à 15/60/95 %, kill, SHA identique | PASS | logique | `cli/t07_resume.rs` (`t07_abort_at_15_percent`, `_60_`, `_95_`, `t07_external_kill_mid_transfer`) ; `rx/resume.rs` ; `ffi/session_e2e.rs::resume_after_destroy_and_recreate_keeps_verified_chunks` ; `rep/M2_synthetic.md` §T07 | Sur téléphone réel : une reprise après arrêt forcé à 43,8 % (4 Mio) PASS, SHA identique (`rep/M3_physique_essai2.md`) ; points 15/60/95 % physiques : NOT RUN (voir Q11). Variante 10 % de pertes ignorée ici, PASS d'après le rapport. |
| T08 | Asynchrone : 20 offsets, 10–30 %, rafales | PASS | logique | `rep/T08_logical.md` ; `rep/M2_synthetic.md` §T08 | Campagne non rejouée ici. |
| T09 | 1 Gio et 10 Gio logiques sans lecture intégrale en RAM | PASS | logique | `rep/T09_logical_1GiB.md`, `rep/T09_logical_10GiB.md` | Non rejoués ici. |
| T09-100 | 100 Gio logique (stress facultatif) | NOT RUN | - | - | En cours sur serveur, aucun résultat. |
| T10 | Matériel : 3 téléphones, 2 écrans | NOT RUN | - | - | Un téléphone (S24+) et un seul écran essayé en réception (interne 120 Hz, HDR actif) ; aucun écran à 60 Hz. |
| T11 | Endurance ≥ 30 min, 1 Gio physique | NOT RUN | - | - | Essai physique le plus long ≈ 6 min et 4 Mio (essai 2), loin de ≥ 30 min et 1 Gio. |
| T12 | UI : débits distincts, chunks réels, ETA indéterminée, caméra relâchée | PARTIEL | unitaire (JVM) + émulateur + matériel (S24+) | `rep/M3_android.md` §4 (35 tests JVM, dont ETA « indéterminée », JSON réels du cœur) et §6 (pause → caméra relâchée, captures d'écran ; émulateur, APK précédente) ; `rep/M3_physique_essai1.md` (contour vert sur les quatre marqueurs ; captures `rep/img/m3_physique_essai1_e1_3.jpg`, `_e1_5.jpg` : état « Réception », chunks 2/4 puis 3/4, « fragments nouveaux 19,2 Kio/s » distinct du « débit utile moyen 18,3 Kio/s ») ; `rep/M3_physique_essai2.md` (écran « Fichier vérifié », « Repris du disque ») | Caméra relâchée en pause sur téléphone réel : non vérifiée (`dumpsys` relevé seulement sur l'émulateur, avec l'APK précédente) ; confirmation de manifeste sur appareil : non consignée. |
| T13 | Aveugle : deux RX simultanés | NOT RUN | - | - | Un seul téléphone. |
| T14 | Adversarial : pas de fichier final incorrect | PASS | unitaire + logique | `cli/t14_adversarial.rs` (5 tests exécutés ici ; attaque lourde ignorée ici, PASS d'après `rep/M2_synthetic.md` §T14) ; `rx/adversarial.rs` (13 tests) | - |
| T-BENCH | Banc comparatif DOSSIER §12 (P0/B, P0 toutes voies, QR, libcimbar, 5 répétitions) | NOT RUN | - | - | Aucun banc comparatif (QR, libcimbar) ni 5 répétitions ; seulement deux essais physiques isolés de VORQALUX. |

## 5. Synthèse

| Statut | Nombre de lignes |
|---|---:|
| PASS | 16 (Q01, Q03, Q08, Q09, TRACE-V2, LIV-BIN, LIV-CLAIMS, T01–T05, T07, T08, T09, T14) |
| PARTIEL | 25 (Q02, Q04–Q07, Q10, Q11, Q14, Q18, Q20, PROTO, Q21, Q24, Q25, Q28, Q29, Q33, Q36, MAT-PC, MAT-ANDROID, MAT-REPLAY, TRACE-V3, LIV-PHYS, T06, T12) |
| FAIL | 0 |
| NOT RUN | 22 (Q12, Q13, Q15–Q17, Q19, Q22, Q23, Q26, Q27, Q30–Q32, Q34, Q35, MAT-WEAR-S, MAT-WEAR-C, T09-100, T10, T11, T13, T-BENCH) |
| Total | 63 lignes |

Deux transferts physiques écran → caméra ont réussi (1 Mio ; 4 Mio avec arrêt forcé et reprise,
SHA identiques, `rep/M3_physique_essai1.md` et `rep/M3_physique_essai2.md`) ; n = 1 chacun, sans
répétition : ils ne valent pas mesure de débit au sens du protocole, et aucun PASS n'en dépend.
Les PASS « logique » et « simulation » ne valent pas mesure de débit réel.

## 6. Problèmes ouverts relevés en établissant la matrice

- Fenêtre de diffusion qui ne se ferme pas : symptôme signalé par l'utilisateur le 2026-12-02
  (« la dernière fenêtre de vorqalux semble planter et ne veut pas se fermer ») ; fenêtre,
  version et cause non établies ; aucun test automatique. Il correspond au risque décrit par
  ADR 0009 : Échap et la fermeture de la fenêtre de diffusion n'envoient que `Command::Stop`
  (`apps/desktop/src/app.rs` l. 491, 500), que le thread de rendu ne lit qu'entre deux
  itérations (`apps/desktop/src/broadcast.rs` l. 602) ; un thread de rendu bloqué dans un appel
  du pilote n'appelle jamais `on_end`, donc la fenêtre plein écran « toujours au premier plan »
  (`broadcast.rs` l. 507) n'est jamais détruite ; à la sortie de l'application, `exiting` attend
  ce thread par `join()` sans délai (`app.rs` l. 570, puis l. 576 pour le thread d'auto-test) ;
  `finish_broadcast` attend aussi sans délai le thread d'auto-test (`app.rs` l. 229). À traiter
  en priorité : attente bornée, retrait du premier plan avant l'attente, journal de phase du
  thread de rendu. Les deux essais physiques se sont, eux, terminés avec un bilan (`phase` =
  `Ended`, `error` = null dans `rep/data/m3_essai1_tx.json` et `m3_essai2_tx.json`).
- Test instable `crates/ffi/tests/session_e2e.rs::full_transfer_padded_stride_typical_channel_exact_sha`
  (1 échec sur 5 exécutions, détail dans ADR 0008).
- `research/reports/T08_logical.md` (l. 48 : fragments incomplets gardés seulement dans le LRU
  d'assemblage) décrit le comportement antérieur à la persistance des fragments V1 (ADR 0007) ; à
  rejouer avant toute comparaison.
- Les traces de l'APK livrée ont `git_commit` = null (TRACE-V2) ; le banc JNI/ART de
  `rep/M3_ffi_arm.md` porte sur une `libvq_ffi.so` antérieure (`c5c2efeb…f256`), pas sur la
  bibliothèque livrée (`1e408a0f…2452`, ADR 0008).
