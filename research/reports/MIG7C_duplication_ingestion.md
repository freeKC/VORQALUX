# MIG-7c : duplication n° 1 (ingestion FF1 de la CLI contre runtime de `vorqalux-rx`)

Pièce de clôture de MIG-7c (`docs/product/SDK_ARCHITECTURE.md` § 17). Date : 2026-12-11. Lignes
relues sur l'arbre final du lot. Abréviations : FD `apps/cli/src/fastdecode.rs`, FR
`apps/cli/src/fastrealtime.rs`, IN `crates/vorqalux-rx/src/runtime/fast/ingest.rs`, CF
`runtime/fast/config.rs`, UT `runtime/util.rs`, SN `runtime/fast/snapshot.rs`. Étiquettes :
CALCUL (lecture du code), DIAGNOSTIC (jugement), TEST (test exécuté).

**Constat.** Ce ne sont plus des copies, mais deux politiques sur un tronc déjà partagé
(`Ff1Ingest`, `Receiver`, `MultiCollector`). Le runtime est une copie adaptée de la CLI
(2026-12-05, lot L8), retouchée ensuite ; la CLI n'a pas bougé depuis. Seul ce qui était
strictement identique est partagé ; le reste est voulu et reste séparé. DIAGNOSTIC

## 1. Table des éléments en double (condensée)

| N° | CLI | Runtime | Verdict | Suite |
|---|---|---|---|---|
| D1 | `hex`, `common.rs` l. 56 | `hex`, UT l. 16 | IDENTIQUE (corps comparé par `diff`) | laissé (hors périmètre du lot) |
| D2 | `parse_tag`, FD l. 70 | `FastConfig::expected_tag`, CF l. 324 | IDENTIQUE hors messages ; « +f » admis des deux côtés | **partagé** (étape A) |
| D3 | `parse_sha256`, FD l. 144 | `expected_sha256`, CF l. 313 (`parse_hex32`, UT l. 29) | DIVERGENT : défaut de la CLI | **corrigé** dans la CLI (§ 3) |
| D4 | `Selector`, FD l. 606 ; choix FD l. 911-917, FR l. 611-613 | filtres `expect_sha` et `expect_tag` cumulés, IN l. 356-357 et 737-758 | DIVERGENT voulu : `--tag` prime, SHA jugé au verdict (FAIL code 3) ; runtime : filtres cumulés | séparé |
| D5 | `note_foreign`, FD l. 762 | `note_foreign`, IN l. 720 | logique équivalente, enregistrement et JSON divergents (`foreign_manifest_list` contre `foreign_manifests`) | séparé |
| D6 | `confirm_pending`, FD l. 780 | `confirm_pending`, IN l. 736 ; `confirm`, IN l. 780 | DIVERGENT (retour immédiat sur manifeste écarté, `Accept::Manual`, erreurs, événements) | séparé |
| D7 | `TagSeen`, FD l. 635 ; `note_tag`, FD l. 1651 | `note_tag`, IN l. 403 ; lecture IN l. 1279 | équivalent par la projection (étiquette, premier instant) ; la CLI ajoute la pente | séparé (non demandé) |
| D8 | `sha_verdict`, FD l. 81 | `file_verdict`, IN l. 1524 | statut équivalent, motifs divergents, relecture facultative côté runtime | séparé |
| D9 | repli FR l. 995-1006 | `IngestCore::verdict`, IN l. 1083-1098 | IDENTIQUE (même ordre, mêmes textes, mêmes entrées) | **partagé** (étape B) |
| D10 | suffixe « temps réel NON TENU », FR l. 1009-1018 | `finish`, IN l. 1058-1074 | DIVERGENT : le runtime ajoute « , un fil a paniqué » | séparé |
| D11 | `handle_states` FD l. 1003, `check_complete` FD l. 1108, `handle` FR l. 1105 | `on_state` IN l. 618, `check_completion` l. 791, `publish` l. 819 | DIVERGENT voulu : horloge, `run_until_idle` contre `poll`, critère de complétion, la CLI cesse d'ingérer une fois complète | séparé |
| D12 | comptes blocs et images, FR | `on_frame` IN l. 545, `on_state` | équivalent | séparé |
| D13 | changement de cœur, FR l. 453-460 | IN l. 603 | DIVERGENT (`cpu_end` absent, cœur ≥ 1024) | séparé |
| D14 | débit utile, FR l. 975-983 | instantané, IN l. 1276-1300 | formule équivalente, entrées divergentes (D11) | séparé |
| D15 | `sha256_file`, `common.rs` l. 258 | `sha256_file`, IN l. 1623 | équivalent au format près (octets contre hex) ; reprise sur `Interrupted` côté CLI | séparé |
| D16 | `ff1_limits(MAX_RX_WINDOW)`, FD l. 911, FR l. 611 | `FastConfig::limits`, CF l. 344 | même base (128), réglages propres au runtime | constante **partagée** (étape A) |
| D17 | `--resume`, FD l. 911-950 | `refresh_attach`, IN l. 913 | DIVERGENT voulu (reprise exigeant un critère contre reprise automatique, `resumed_outside_filters`) | séparé |

Verdicts D1 à D17 : CALCUL (lecture, revérifiée sur l'arbre final). Équivalences de D2, D9 et
D16 confirmées par TEST (§ 2).

## 2. Ce qui a été partagé

**Étape A.**
- FD et FR importent par la façade (`vorqalux_rx::ff1`, `vorqalux_rx::ff1::realtime`) les
  éléments de `vq_rx::ff1` et `vq_fast::ff1` que sa liste blanche réexporte déjà ; rien n'est
  ajouté à la liste blanche. Les types du récepteur logique (`vq_rx::{ManifestInfo, RxError,
  RxState, Receiver, FinalFile}`) restent importés de `vq-rx` : hors des modules visés.
- Fenêtre : `ff1_limits(vorqalux_rx::ff1::MAX_RX_WINDOW)` au lieu de
  `vq_sched::MAX_FAST_WINDOW` (même valeur 128, égalité testée par
  `crates/vorqalux-rx/tests/dimensionnement.rs`). FD et FR n'importent plus `vq-sched` hors
  test ; le test d'émission de FD l'emploie toujours.
- `parse_tag_hex(&str) -> Result<[u8; 8], TagHexError>` (UT l. 63, `#[doc(hidden)]`, erreurs
  `Length` et `Digit`) : appelée par `parse_tag` (FD) et `expected_tag` (CF), qui gardent leurs
  messages à l'octet (tests ajoutés des deux côtés). Le « + » en tête de paire (« +f » vaut
  0x0f, règle de `u8::from_str_radix`) est conservé et documenté ; test table UT
  `tag_hex_table`.

**Étape B.** `runtime::fast::verdict::fallback_verdict(refusal: Option<&str>, suspended: bool,
symbols: u64, manifests: u64, verified: u32) -> (String, String)` : REFUSED (motif tel quel),
SUSPENDED « session suspendue », NOTHING_RECEIVED « rien reçu », INCOMPLETE « {n} chunks
vérifiés », dans cet ordre. Appelée par `IngestCore::verdict` (IN) et par le repli de FR ; le
verdict d'un fichier publié et le suffixe « temps réel NON TENU » restent de chaque côté ; FD
garde son repli (motifs détaillés : mire, verrouillage, sélecteur, jeu tronqué). Test table
`fallback_verdict_table`.

## 3. Correctif de la CLI (hors migration)

`parse_sha256` (FD l. 144) découpait l'entrée par octets : une entrée non ASCII de 64 octets
faisait paniquer l'analyse de `--expect-sha256` (TEST : « end byte index 2 is not a char
boundary » avant correctif), et « +f » répété était admis. Elle appelle désormais `parse_hex32`
du runtime après le contrôle de longueur : mêmes messages, mêmes valeurs pour les entrées
valides (minuscules ou majuscules), refus sans panique des autres. Test
`sha_parse_rejects_non_ascii_and_plus`.

## 4. Ce qui reste séparé, et pourquoi (DIAGNOSTIC)

- Choix de session de la CLI (`Selector` exclusif, `--tag` prioritaire, `session_selection`,
  textes « --… ») : contrat de l'outil de recherche, figé par `apps/cli/tests/ff1_decode.rs`
  (code 3) et par les rapports du relevé.
- Politique de l'application (`Accept::Manual`, `confirm`, `display_state`, reprise automatique
  sans filtre, `resumed_outside_filters`, événements) : contrat de l'ABI et de l'interface.
- Boucle d'ingestion (D11) : la CLI veut un résultat reproductible (horloge capteur,
  `run_until_idle`, arrêt à la complétion) ; le runtime ne doit jamais bloquer (`poll`, horloge
  monotone, ingestion continue de plusieurs sources).
- Schémas JSON (`foreign_manifest_list` contre `foreign_manifests`, `sha_match`,
  `expected_match`, verdict à relecture facultative) : figés de part et d'autre.
- Mesures de recherche de la CLI (pente, CSV, `TypeLedger`, correction d'horodatage,
  `reprise.json`) et instrumentation du runtime (empreintes, trace, latences, cœurs).
- Non faits, par décision : suivi d'étiquettes commun (D7), noyau de consentement (D5, D6 : il
  faudrait aligner D6 (a), changement de comportement), verdict SHA commun (D8), la CLI sur
  `FastSession` (change les sorties). D10 et D13 restent des écarts connus, à aligner seulement
  en lot nommé.

MIG-7 ne retire aucune dépendance directe de la CLI aux couches 1 et 2 (DEP-4, A14 au § 20 de
`SDK_ARCHITECTURE.md`) : la décision sur la dérogation revient au propriétaire.
