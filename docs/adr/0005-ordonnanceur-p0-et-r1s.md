# ADR 0005 : Ordonnanceur, carrousel P0 de référence, R1-S affine et entrelacement expérimentaux

Date : 2026-12-02 ; Statut : accepté

## Contexte

DOSSIER §7.1 fixe le carrousel P0 : quatre voies B, H, V, D indépendantes ; offset de départ
floor(lane·C/4) ; ordre bloc_i = (offset + i) mod C ; par visite K sources puis R = ceil(K/4)
réparations d'ESI K + (4e + lane)·R + j ; retour à e = 0 avant de dépasser 0xffffff ; 8 fragments
consécutifs par symbole ; un slot sur 16 (compteur propre à chaque voie) réservé au fragment
floor(slot/16) mod 8 du manifeste. Il cite une « variante mesurée » : permutation affine
a·i + b mod C, gcd(a, C) = 1, graine du manifeste. RECHERCHE_V2 §3.2 précise le scheduler de
recherche R1-S (« pas encore sur fil ») : permutation affine par tour et par voie, a et c tirés de
SHA-256(manifest_id ‖ domaine ASCII ‖ r_u64be ‖ l_u8), méthode uniforme documentée, comparaison
avec l'ordre linéaire, des fenêtres de W blocs, etc.

## Décision

Crate `vq-sched` (`crates/sched/src/policy.rs`), trait `SchedulePolicy` (un appel `next(lane)` =
un slot de cette voie), mécanique de flux commune (`Core`) et trois politiques qui ne diffèrent
que par l'ordre des blocs et des symboles :

1. **`P0Carousel` : profil de référence.** Il était le défaut de `PolicyChoice` jusqu'à
   l'ADR 0010 ; depuis, l'émetteur part de la fenêtre conjointe (`joint:64`) et P0 reste le
   défaut de `TxSession::open_default` et des commandes `vorqalux logical|sim|export-frames`.
   Ordre exact du DOSSIER §7.1, mémoire constante indépendante de C, arithmétique en u64 pour
   les offsets et ESI. `Geometry::new` refuse C = 0, C = 0xffffffff, K = 0 et les géométries
   dont la plage de réparation de la voie D à e = 0 dépasse la borne d'ESI.
2. **`R1sAffinePolicy` : EXPÉRIMENTAL** (`is_reference_p0()` = faux). Au cycle r de la voie l, la
   position i visite le bloc (a·i + c) mod C avec (a, c) = `r1s_affine_params(manifest_id, r, l, C)` :
   - s = SHA-256(manifest_id ‖ `"VQ-R1S-AFFINE-v1"` ‖ u64be(r) ‖ u8(l)) ;
   - flux de mots u64 big-endian SHA-256(s ‖ u64be(compteur)), quatre mots par condensé ;
   - tirage uniforme dans [0, n) par rejet des mots ≥ floor(2^64/n)·n ;
   - a : premier tirage dans [0, C) premier avec C (au plus 2^16 tirages, repli déterministe
     a = 1) ; puis c : un tirage dans [0, C) ; C = 1 → (1, 0).
   r est le **compteur de cycles** de la voie (jamais remis à 0), distinct de l'époque de
   réparation e (qui revient à 0 avant l'épuisement des ESI). Chaque cycle reste une bijection.
3. **`InterleavedPolicy { window }`, EXPÉRIMENTAL** : ordre des blocs de P0, symboles entrelacés
   par rang entre W blocs consécutifs (W ≤ `MAX_INTERLEAVE_WINDOW` = 32) ; W = 1 redonne P0.
   Motivation : répartir une rafale de pertes sur W blocs.

Communs aux trois : ESI de réparation et slots manifeste identiques à P0 ; états sérialisables
(`save_state` / `restore_state`, `POLICY_STATE_LEN`, identifiant de politique inscrit) pour la
reprise de l'émetteur ; `vq-sched` n'a aucune entrée venant d'un récepteur (émetteur aveugle).

## Alternatives examinées

| Option | Statut |
|---|---|
| Tirage indépendant avec remise des blocs | Rejeté par le DOSSIER §7.1 (« pas de tirage indépendant avec remise ») : pas de couverture garantie par cycle. |
| Permutation affine figée pour toute la session (une graine par manifeste) | Non retenu pour R1-S : RECHERCHE_V2 §3.2 demande une permutation par tour et par voie. |
| Poids par voie q_l, budgets m_l, débits rate_l (RECHERCHE_V2 §3.2) | NON IMPLÉMENTÉ : seule la permutation est codée. |
| Stratégie « symboles systématiques uniques » (RECHERCHE_V2 §3.2) | NON IMPLÉMENTÉ. |

## Écarts au DOSSIER / RECHERCHE

- Aucun écart sur P0 : l'ordre est vérifié contre une énumération directe de la spécification.
- R1-S et l'entrelacement **ne sont pas sur le fil** : un récepteur n'a pas besoin de connaître la
  politique (identité de symbole = (manifest_id, bloc, ESI)) ; l'émetteur Windows et la CLI
  n'exposent aucune option de politique (aucune occurrence de `PolicyChoice` sous `apps/`) et
  émettent donc toujours P0. Les variantes ne sont exercées que par les tests de `vq-sched`.
- Les critères R1 de RECHERCHE_V2 §3.3 (gain en uniques/s, doublons, couverture, coût CPU/IO
  comparés à P0 à budget égal) n'ont **pas** été mesurés : Q14 PARTIEL (voir `research/MATRIX.md`).
- Pour C très petit (C = 1), les quatre voies démarrent au même bloc : H, V, D émettent les mêmes
  symboles sources dans le même ordre et à la même cadence (seules leurs réparations, d'ESI
  K + (4e + lane)·R + j, diffèrent : `crates/sched/src/policy.rs`, en-tête l. 10-11) ;
  comportement normatif P0 (DOSSIER §7.1 « pour C très petit, les voies peuvent se
  chevaucher »), constaté en simulation (`research/reports/M2_synthetic.md` §T05, qui emploie la
  formulation approchée « même flux »).

## Preuves

- Ordre P0 : `crates/sched/tests/p0_order.rs` (`p0_matches_spec_enumeration`,
  `lanes_are_independent`, `epoch_wraps_with_injected_limit`,
  `repair_esis_disjoint_between_lanes_and_visits`, `manifest_slots_never_skip_data`,
  `state_roundtrip_resumes_exactly`, `state_with_valid_crc_but_bad_fields_is_rejected`,
  `interleaved_policy_order`).
- R1-S : `crates/sched/tests/r1s.rs` (`r1s_params_match_python_oracle` contre
  `crates/sched/tests/oracle/r1s_vectors.py`, `r1s_params_are_units_and_in_range`,
  `r1s_each_round_is_a_bijection`, `r1s_state_roundtrip_recomputes_permutation`).
- Couverture : `crates/sched/tests/coverage.rs` (`each_lane_alone_covers_everything_in_one_cycle`,
  `manifest_complete_within_128_slots_from_any_entry`).
- Bout en bout logique : `crates/sched/tests/end_to_end.rs` (`experimental_policies_end_to_end` ;
  `burst_losses_p0_vs_interleaved` est `#[ignore]` et n'a pas été exécuté pour cet ADR).

## Conséquences

- Les variantes R1 peuvent être comparées à P0 sans toucher au récepteur ni au format.
- L'oracle Python de R1-S (`r1s_vectors.py`) est interne au dépôt, écrit pour ce projet : il n'est
  pas une fixture du kit.
- Le cache d'encodeurs RaptorQ de `TxSession` est relevé à 4 voies × W blocs (au plus 128) pour
  l'entrelacement ; l'ordre de grandeur mémoire (≈ 0,8 Mo par encodeur pour K = 1025) est une
  estimation non mesurée (commentaire de `crates/sched/src/session.rs`).
