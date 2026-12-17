# ADR 0003 : Stockage du récepteur, segments append-only et `commits.log`, sans SQLite

Date : 2026-12-02 ; Statut : accepté

## Contexte

DOSSIER §8 propose, par session : `manifest.bin`, métadonnées **SQLite WAL**, `file.part` à accès
aléatoire 64 bits, journal de fragments/symboles append-only ou fichiers segmentés, avec un index
de clés (block_id, esi) et (block_id, esi, frag). Exigences associées : fsync par lots bornés,
commit d'index après données durables, troncature du suffixe non indexé au redémarrage, compaction
par bloc dès commit vérifié, plafond de 1,5·S + 64 Mio de données temporaires, aucun chunk
VERIFIED perdu, mémoire bornée (LRU de 4 à 8 décodeurs, 256 Mio RSS cible sur Android).

## Décision

Le récepteur `vq-rx` (`crates/rx`) n'utilise **aucune base de données**. Répertoire de session :
`sessions/<manifest_id hex>/{manifest.bin, file.part, commits.log, symbols/, final/}`
(`crates/rx/src/session.rs`, constantes `MANIFEST_FILE`, `PART_FILE`, `LOG_FILE`, `SYMBOLS_DIR`,
`FINAL_DIR`).

1. **Magasin de symboles** (`crates/rx/src/store.rs`) : un fichier `symbols/seg-GGGGGGGG.seg` par
   groupe de B blocs (`Limits::group_blocks`, 8 par défaut, figé par session). En-tête de 32 octets
   (magic `VQRXSEG1`, version 1, groupe, B, tag, CRC32C) puis enregistrements de taille fixe de
   268 octets : block_id, masque de fragments, ESI 24 bits, 256 octets, CRC32C. **Aucun index par
   symbole**, ni en RAM ni sur disque : un bloc est relu en balayant le seul segment de son groupe
   quand il devient décodable ou que son état de déduplication a été évincé.
2. **Sémantique de crash** : un enregistrement est valide si et seulement si son CRC32C l'est ;
   la queue déchirée est tronquée à l'ouverture. Écritures tamponnées, fsync par lots à
   l'initiative de l'appelant (`Limits::fsync_interval_ms`, 1000 ms par défaut). Un tampon dont le
   vidage échoue (disque plein) reste ouvert et sera écrit à sa place au vidage suivant.
3. **Journal des commits** (`crates/rx/src/commits.rs`) : `commits.log` append-only, en-tête de
   52 octets (magic `VQRXLOG1`, B, manifest_id, CRC32C), entrées `len | corps | CRC32C` de types
   `Verified` (bloc, longueur, **preuve Merkle**), `Revoked`, `Finalized` (SHA-256). Ordre de
   durabilité d'un chunk : octets réels dans `file.part` → fsync → entrée `Verified` → fsync
   (`docs/ARCHITECTURE.md` §3.7). La preuve conservée permet de revérifier `file.part` avec la
   seule racine du manifeste (`Limits::reverify_on_open`).
4. **Compaction** : les enregistrements des blocs VERIFIED sont morts ; un segment est supprimé
   quand il ne contient plus que des morts, ou réécrit (temporaire, fsync, renommage atomique)
   quand les morts dominent et qu'il dépasse 4 Mio (`COMPACT_MIN_BYTES`, pour limiter l'usure de
   la flash).
5. **RAM** : 12 octets d'état par chunk (`Slot`), seule structure proportionnelle à C ; LRU
   d'assemblage, de déduplication (`tracked_blocks` = 256), de décodeurs actifs
   (`active_decoders` = 6) ; tampon avant manifeste 4 Mio / 30 s (`crates/rx/src/limits.rs`).
6. **Plafond disque** : `Limits::temp_cap_for(S)` = 1,5·S + 64 Mio par défaut ; `disk_budget`
   fourni par l'appelant (StatFs sur Android) ; état LOW_STORAGE avec hystérésis.

## Alternatives examinées

| Option | Raison du rejet |
|---|---|
| SQLite WAL + index (bloc, ESI) → offset (DOSSIER §8) | Index proportionnel au nombre de symboles en attente (des millions sous fortes pertes) et dépendance C : en-tête de `crates/rx/src/store.rs` (l. 3-6). Compilation croisée NDK, surface de code natif et double sémantique de crash (celle de SQLite plus celle de `file.part`, à coordonner) : argument de cet ADR, non mesuré. |
| Un fichier par symbole ou par bloc | NON ÉVALUÉ dans le dépôt (aucune mesure) ; nombre d'inodes et de fsync proportionnel aux symboles. |
| Base clé-valeur embarquée en Rust | NON ÉVALUÉ dans le dépôt. |

## Écarts au DOSSIER

- **Pas de SQLite** (DOSSIER §8 « metadata SQLite WAL ») : remplacé par `commits.log` + segments.
  L'exigence fonctionnelle (commit transactionnel après données durables, troncature du suffixe non
  indexé, compaction après commit) est conservée.
- **Pas d'index d'offsets** (DOSSIER §8 « index de offsets ») : remplacé par un balayage
  séquentiel du segment du groupe. Coût : relecture d'un segment à chaque défaut de cache de
  déduplication (`Limits::tracked_blocks` doit couvrir la fenêtre d'entrelacement de l'émetteur).
- Le format est **versionné** (version 1) et lu aussi par `vq-ffi`
  (`nativeListSessionsJson` relit `commits.log`, voir `research/reports/M3_ffi_arm.md` §7) : tout
  changement de format doit être répercuté et détecté par
  `resume_after_destroy_and_recreate_keeps_verified_chunks` (`crates/ffi/tests/session_e2e.rs`).

## Preuves

- Reprise et crash : `crates/rx/tests/resume.rs` (`t07_drop_at_15_percent`, `t07_drop_at_60_percent`,
  `t07_drop_at_95_percent`, `t07_crash_truncation_at_15_60_95_percent`,
  `reverify_on_open_detects_altered_part_file`, `final_sha_mismatch_reverifies_and_revokes_bad_chunk`) ;
  `apps/cli/tests/t07_resume.rs` (arrêt brutal du processus par `std::process::abort` et
  `Child::kill`, voir `research/reports/M2_synthetic.md` §T07).
- Bornes : `crates/rx/tests/bounds.rs` (`ram_stays_bounded_with_many_partial_blocks`,
  `interleaved_128_blocks_does_not_reload_segments_per_symbol`,
  `disk_cap_reclaims_dead_records_then_reports_low_storage`…).
- Robustesse des fichiers persistés : `crates/rx/tests/robustness.rs`
  (`garbage_in_persisted_files_never_panics`).
- Volume : `research/reports/T09_logical_1GiB.md` et `research/reports/T09_logical_10GiB.md` (simulation
  logique ; non réexécutés pour cet ADR).

## Conséquences

- Aucune dépendance native dans le récepteur ; même code sur PC et Android.
- La sémantique de crash repose sur `fsync`/`sync_data` du système de fichiers ; seule la
  troncature de queue et l'arrêt brutal du processus sont testés. Une **coupure d'alimentation
  réelle** (cache disque non vidé) n'a pas été testée : NOT RUN.
- Les symboles de réparation reçus restent sur disque jusqu'à la vérification de leur bloc ; sous
  fortes pertes, l'usage disque est borné par le plafond temporaire, pas par un index.
- Les requêtes de diagnostic (« quels symboles pour le bloc b ? ») coûtent un balayage de segment ;
  aucun outil SQL n'est disponible pour inspecter une session.
