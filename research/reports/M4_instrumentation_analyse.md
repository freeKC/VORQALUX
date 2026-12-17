# M4, instrumentation : analyse des traces (`vorqalux analyze-trace`)

Date : 2026-12-02. Lot « ANALYSE » du workflow d'instrumentation du pipeline. Contrat :
`docs/TRACE_FUNNEL.md` (funnel_version 1), code de référence `crates/rx/src/funnel.rs`.

Nature des chiffres : chacun est suivi de sa nature. **[MESURE]** = sortie de l'outil sur les
traces matérielles réelles de l'essai 2 (téléphone et écran réels, `research/reports/data/`) ;
**[SIMULATION]** = simulation optique `vq-sim` (aucune mesure physique) ; **[TEST]** = test
automatique. Nouvel essai matériel (téléphone, écran) : **NOT RUN** (téléphone non branché,
aucune fenêtre plein écran ouverte).

## 1. Ce qui a été fait

1. **Traces de la CLI au format du récepteur Android** (`apps/cli/src/trace.rs`, `rxdrive.rs`,
   `optical.rs`, `sim.rs`, `logical.rs`, `decode.rs`). Champ `funnel` (`vq_rx::Funnel`) dans les
   lignes `progress` sans voie et `complete` / `fail`, `null` ailleurs (contrat §6.1) ; relevé
   initial à l'instant 0, avant la première capture ou le premier paquet, pour que les débits
   globaux couvrent toute la fenêtre. Étage PHY rempli par `sim` et `decode-frames`
   (`OpticalStats::phy_counters` : images vues, démodulées, verrouillées, couples tuile × voie
   actifs, tentatives RS, paquets valides, échecs, SNR faible, octets corrigés ;
   `packets_dropped = 0`, la CLI remet tout au récepteur), `null` en `logical`.
   `packets_manifest`, `packets_data` et `symbols_completed` sont comptés par
   `RxDriver::ingest` (`ptype` et issue de `ingest_v1`), le partage optique / repris par
   `set_verified_at_attach`. Lignes `tiles` nouvelles (même forme que la trace Android : `tile`,
   `frames_visible`, `valid`, `rs_fail`, `low_snr`) dans `sim` et `decode-frames` ;
   `sim_time_ns` renseigné aussi par `decode-frames` (horodatage des images depuis la première).
   Aucun champ existant retiré ni renommé ; signatures JNI, format des paquets et ordre
   d'émission inchangés.
2. **Bilan et journal de l'émetteur simulé** (`apps/cli/src/emission.rs`) :
   `vorqalux sim --tx-report tx.json --tx-log tx.jsonl` écrit l'objet `emission` du contrat
   (§6.2) et une ligne `present` par présentation, plus `start` / `end`. Chaque mot de code
   affiché est relu (`PacketV1::from_wire`) pour être classé (manifeste, données source ou
   réparation, bourrage, dernier fragment d'un symbole). Extension propre à la simulation :
   `rx_clock_offset_s` (instant de la présentation 0 sur l'horloge `sim_time_ns` du récepteur du
   même processus), qui permet un recalage exact. Le code de `vorqalux-tx` n'est pas utilisé :
   seul le document fait foi.
3. **Commande `vorqalux analyze-trace`** (`apps/cli/src/trace_analysis.rs`), §2.
4. **Tests** : `apps/cli/tests/analyze_trace.rs` (10 tests d'intégration, dont 5 ajoutés après
   relecture) et 5 tests unitaires du module (§5).
5. **Corrections après relecture** : §7.

## 2. Usage

```
vorqalux analyze-trace RX.jsonl [RX2.jsonl …] [--tx BILAN.json] [--txlog JOURNAL.jsonl]
    [--window 10] [--offset-s S] [--offset-uncertainty-s U] [--rx-offset-s S …]
    [--stall-min-s 5] [--loss-threshold 0.1] [--json] [--csv FICHIER]
```

- Traces du récepteur dans l'ordre chronologique, une par exécution du récepteur (reprise après
  arrêt : avant, après). Un changement de `run_id` dans un fichier ouvre un nouveau segment.
- Placement des segments sur un axe commun : `--rx-offset-s` (une valeur par segment), sinon UTC
  des traces, sinon enchaînement sans écart (écart réel inconnu, non compté, signalé). Recalage
  de l'émetteur : `--offset-s` (instant de sa présentation 0 sur l'axe du récepteur, incertitude
  `--offset-uncertainty-s`), sinon UTC des deux côtés (incertitude déclarée, 1 s par défaut),
  sinon exact en simulation (`rx_clock_offset_s`). Méthode, décalage et incertitude sont
  toujours écrits : les deux appareils n'ont **aucune horloge commune**.
- Horloge d'un segment : `sim_time_ns` si tous ses relevés le portent (temps simulé de `sim`,
  horodatage des images de `decode-frames`), sinon `monotonic_ns`.
- Bilan émetteur : objet `emission` (racine ou clé `emission`), ou bilan historique de
  `vorqalux-tx` 0.1.0 (`stats.lanes[].packets`, `stats.elapsed_s` ; géométrie P0 supposée et
  annoncée). Un journal `--txlog` seul suffit (ligne `end`, ou résumé tiré des lignes `present`).
- Sorties : texte (défaut), JSON (`--json`), CSV des fenêtres (`--csv` ; des intervalles avec
  `--window 0`), séparateur virgule, point décimal, champ vide = inconnu. Codes : 0 ; 1 si aucune
  trace n'a deux relevés datés ou si un fichier est illisible ; 64 option hors domaine ou bilan
  émetteur non reconnu.

JSON (`analysis_version = 1`) : `source`, `nature`, `geometry`, `entrees[]` (lignes invalides,
trop longues, événements inconnus, hors bornes, relevés mal datés), `segments[]` (horloge,
placement, débits du segment, statut, temps au premier accrochage, `time_to_lock_ms`),
`rx_window`, `series[]` (un `FunnelRates` par couple de relevés consécutifs, contrat §6.3),
`fenetres[]` (débits par fenêtre, `brut_affiche_octet_s` du journal recalé, Kio/s), `global`,
`global_kio_s`, `global_comptes` (somme des segments), `bout_en_bout` (axe commun, et jusqu'au
dernier chunk), `etats`, `sans_symbole_nouveau`, `pertes_par_voie` (par voie, par segment,
périodes, changements de régime), `instants_des_chunks`, `attente_finale`, `tuiles`, `emission`,
`rapprochement`, `reception_par_paquet_emis`, `correlation_journal`, `avertissements`.

### 2.1 Bases de calcul

- **`funnel`** : débits et rendements du contrat §4. `Counts::rates` reproduit
  `Funnel::rates_since` (test unitaire `counts_rates_match_funnel_rates_since`, 17 grandeurs),
  et `utile_final` applique la règle de `vq-rx` elle-même (sessions créées ou reprises, journal
  des commits rejoué). Complément propre à l'analyse (§7, défaut 1) : quand cette règle rend
  `null` sur l'intervalle d'une reprise et qu'aucune session n'existait au relevé antérieur
  (`sessions_created + sessions_resumed = 0`, une seule au relevé postérieur), les octets
  optiques de l'intervalle valent `bytes_verified_optical` du relevé postérieur ; une reprise
  par-dessus une session déjà ouverte reste `null`.
- **Global et fenêtres** : compteurs cumulés en différence premier → dernier relevé ; octets
  optiques (`utile_final`) en **somme des intervalles consécutifs** (un niveau de session ne se
  soustrait pas à travers une reprise), à défaut différence premier → dernier.
- **`historique`** (traces 0.1.0 sans `funnel`) : `brut_recu_correct` et `corrige` ←
  `packets_valid` (toutes voies) ; `rendement_rs` ← `packets_valid / (packets_valid +
  rs_failures)` (définition I7) ; symboles nouveaux ← `unique_symbols`, doublons ←
  `duplicate_symbols` (sans le tampon avant manifeste) ; `utile_final` ← différence de
  `optical_verified_bytes` (Android), ou de `verified_bytes` tant que rien n'est vérifié, ou pour
  une trace CLI sans reprise. Fragments, verrouillage, remise, décodage : `null`, jamais 0.
- Fenêtres : alignées sur le premier relevé du segment ; une fenêtre va du dernier relevé de la
  précédente au dernier relevé avant sa borne, sa durée réelle est `seconds`.

### 2.2 Détections

- **Sans symbole nouveau** : intervalles consécutifs où `Δsymbols_new = 0` alors que
  `Δpackets_valid > 0`, hors fin de transfert ; un intervalle entièrement en pause ne rompt pas
  la période. Chaque période porte ses tentatives RS, ses échecs RS + CRC et leur rapport
  (`taux_echec_rs`). Interprétation écrite : `Δfragments_new > 0` ⇒ symboles incomplets ou
  recaptures après éviction ; `Δfragments_new = 0` (ou trace sans entonnoir) et taux d'échec
  ≤ `--loss-threshold` ⇒ rediffusion de données déjà reçues **probable** (queue
  d'ordonnancement), non établie sans journal de l'émetteur ; taux plus élevé ou inconnu ⇒
  « des fragments nouveaux affichés puis perdus optiquement ne peuvent pas être exclus ». Le
  récepteur seul ne voit ni les états jamais capturés ni le contenu des captures perdues :
  l'outil n'affirme jamais « pas une perte optique » (§7, défaut 3).
- **Pertes par voie** : taux d'échec RS + CRC **par capture de tuile** (lignes `progress` par
  voie), total et par segment, périodes au-dessus de `--loss-threshold`, changements de régime
  (taux toutes voies sur 5 intervalles avant / après, écart ≥ 5 points, ≥ 100 tentatives de
  chaque côté, maximum local).
- **Chunks** : instant du premier relevé atteignant chaque palier (un palier présent dès le
  premier relevé d'une trace ou apporté par une reprise n'est pas un instant optique) ; attente
  entre l'avant-dernier et le dernier chunk, encadrée par les relevés voisins.
- **Premier accrochage** : premier événement `lock` depuis le début de la trace, et
  `time_to_lock_ms` du récepteur Android.
- **Tuiles** (lignes `tiles`) : échecs et SNR faible par tuile, par rangée (grille 6 × 3,
  `vq_phy::profile::TILE_COLS`) et par voie.
- **Réception par paquet émis** (avec bilan) : captures valides par seconde / paquets affichés
  par seconde, par voie : **pas un taux de réception par paquet émis** (recaptures comprises) ;
  captures (`captures_valides_observees`) et durée (`secondes_observees`) prises sur les mêmes
  intervalles, hors pause et hors fin de transfert ; `captures_valides` garde le total brut ;
  avec un bilan `emission` : fragments nouveaux / paquets de manifeste et de données affichés
  (borne, conditions écrites dans la sortie).
- **Journal émetteur** : rafraîchissements manqués recalés, rapprochés des changements de régime
  de pertes ; coïncidences à ± (incertitude + intervalle médian entre relevés), nombre attendu
  par hasard (part de la fenêtre couverte). Corrélation temporelle simple, pas une causalité.

## 3. Exemple réel : essai 2 (traces matérielles 0.1.0)

Les décalages des traces sont ceux retenus par `M4_etude_fragments.md` §2.4 (trace 2 à +101,4 s,
±1 s) ; ils viennent de ce rapport, pas de l'outil (les traces ont `utc = null`).

```
vorqalux analyze-trace research/reports/data/m3_essai2_trace_avant_arret.jsonl \
    research/reports/data/m3_essai2_trace_apres_reprise.jsonl \
    --tx research/reports/data/m3_essai2_tx.json --rx-offset-s 0 --rx-offset-s 101.4
```

Sortie complète **[MESURE]** (débits tirés de compteurs relevés environ une fois par seconde) :

```
[MESURE matérielle] MESURE matérielle : traces du récepteur sur appareil réel ; les débits sont dérivés de compteurs relevés environ une fois par seconde
trace 0 m3_essai2_trace_avant_arret.jsonl : 474 lignes, 89 relevés (0 avec entonnoir), 0 invalides, 0 trop longues, 0 événements inconnus, 0 hors bornes, 0 relevés mal datés
trace 1 m3_essai2_trace_apres_reprise.jsonl : 1475 lignes, 278 relevés (0 avec entonnoir), 0 invalides, 0 trop longues, 0 événements inconnus, 0 hors bornes, 0 relevés mal datés
segment 0 (m3_essai2_trace_avant_arret.jsonl, run rx-29422-18ed7c4d12c8b308) : horloge monotonic_ns, placement declare (décalage 0.000 s), 89.7 s observées, 89 relevés, base historique, statut -, chunks 7 ; premier accrochage 5.37 s après le début (time_to_lock_ms 4354)
segment 1 (m3_essai2_trace_apres_reprise.jsonl, run rx-10726-18ed7c6463f304ed) : horloge monotonic_ns, placement declare (décalage 101.400 s), 280.5 s observées, 278 relevés, base historique, statut PASS, chunks 16 ; premier accrochage 1.47 s après le début (time_to_lock_ms 0)
[MESURE matérielle] entonnoir global (370.2 s observées, somme des segments) :
  brut affiché (émetteur)            120055.6 octet/s      117.24 Kio/s  
  brut reçu correct                  153078.6 octet/s      149.49 Kio/s  rendement RS 88.1 % ; verrouillage -
  corrigé (60 o, CRC compris)         95674.1 octet/s       93.43 Kio/s  remise -
  fragments nouveaux                        - octet/s           - Kio/s  nouveauté -
  fragments doublons                        - octet/s           - Kio/s  
  fragments inutiles                        - octet/s           - Kio/s  
  symboles/s : nouveaux 44.36, doublons 3.40, inutiles - ; rendement symboles -, décodage -
  utile final (Merkle, optique)        11329.8 octet/s       11.06 Kio/s  utile/nouveaux - ; global 7.4 %
  bout en bout : 4194304 octets optiques en 381.9 s = 10982.9 octet/s (10.73 Kio/s)
  jusqu'au dernier chunk : 361.9 s, 11588.1 octet/s (11.32 Kio/s)
[MESURE matérielle] temps : observé 370.2 s ; accroché 337.5 s (91.2 %), pas d'écran 10.1 s (2.7 %), sans image 1.5 s (0.4 %), pause 2.0 s (0.5 %), terminé 19.1 s (5.2 %) ; avant le premier relevé 2.0 s
  méthode : accroché = intervalle avec au moins un paquet valide (trace sans entonnoir PHY) ; pas d'écran = aucun paquet valide ; sans image = frame_id inchangé ; terminé = après complete
[MESURE matérielle] périodes sans symbole nouveau avec paquets valides (≥ 5 s) : 4 période(s), 105.0 s au total, la plus longue 76.4 s
  segment 1 de 175.6 à 184.7 s (9.1 s) : 18589 paquets valides (2032.3 /s), chunks 11→11 ; paquets valides sans symbole nouveau (trace sans entonnoir, fragments non distingués) ; taux d'échec RS faible (5.4 %, seuil 10.0 %) : rediffusion de données déjà reçues ou de chunks déjà vérifiés probable (queue d'ordonnancement), non établie sans journal de l'émetteur (des états jamais capturés ne laissent aucune trace côté récepteur)
  segment 1 de 236.5 à 245.7 s (9.2 s) : 9355 paquets valides (1017.2 /s), chunks 14→14 ; paquets valides sans symbole nouveau (trace sans entonnoir, fragments non distingués) ; taux d'échec RS élevé (21.0 %) : sans journal de l'émetteur, des fragments nouveaux affichés puis perdus optiquement ne peuvent pas être exclus
  segment 1 de 260.9 à 337.3 s (76.4 s) : 142559 paquets valides (1865.1 /s), chunks 15→15 ; paquets valides sans symbole nouveau (trace sans entonnoir, fragments non distingués) ; taux d'échec RS faible (4.0 %, seuil 10.0 %) : rediffusion de données déjà reçues ou de chunks déjà vérifiés probable (queue d'ordonnancement), non établie sans journal de l'émetteur (des états jamais capturés ne laissent aucune trace côté récepteur)
  segment 1 de 351.5 à 361.7 s (10.2 s) : 19714 paquets valides (1928.2 /s), chunks 15→15 ; paquets valides sans symbole nouveau (trace sans entonnoir, fragments non distingués) ; taux d'échec RS faible (2.6 %, seuil 10.0 %) : rediffusion de données déjà reçues ou de chunks déjà vérifiés probable (queue d'ordonnancement), non établie sans journal de l'émetteur (des états jamais capturés ne laissent aucune trace côté récepteur)
[MESURE matérielle] chunks : 16 au total (transfert complet) ; avant-dernier à 260.9 s, dernier à 363.0 s : attente 102.1 s (entre 101.9 et 103.1 s), 28.2 % du temps écoulé ; instants = premiers relevés où le palier est atteint (résolution : intervalle entre relevés)
  instants (chunks@s) : 3@57.0 4@60.0 5@87.6 7@88.6 8@123.7 10@147.1 11@175.6 13@221.2 14@236.5 15@260.9 16@363.0
[MESURE matérielle] pertes par voie (taux d'échec RS + CRC par CAPTURE de tuile (une tentative par tuile d'image verrouillée), pas par paquet émis : un état affiché est photographié plusieurs fois) :
  voie B : 161179 captures valides, 12315 échecs (7.1 %) ; 161179 captures valides en 349.9 s de transfert hors pause = 460.7 captures valides/s ; 105 s au-dessus de 10.0 % (17 période(s))
    segment 0 : 1.2 % ; segment 1 : 9.1 %
  voie H : 140474 captures valides, 24165 échecs (14.7 %) ; 140474 captures valides en 349.9 s de transfert hors pause = 401.5 captures valides/s ; 158 s au-dessus de 10.0 % (22 période(s))
    segment 0 : 6.8 % ; segment 1 : 17.5 %
  voie V : 146532 captures valides, 22519 échecs (13.3 %) ; 146532 captures valides en 349.9 s de transfert hors pause = 418.8 captures valides/s ; 145 s au-dessus de 10.0 % (23 période(s))
    segment 0 : 5.1 % ; segment 1 : 16.2 %
  voie D : 142128 captures valides, 21097 échecs (12.9 %) ; 142128 captures valides en 349.9 s de transfert hors pause = 406.2 captures valides/s ; 150 s au-dessus de 10.0 % (23 période(s))
    segment 0 : 3.5 % ; segment 1 : 16.3 %
  changements de régime : 8 s : 31.6 %→8.0 % ; 22 s : 4.1 %→19.9 % ; 129 s : 29.2 %→36.1 % ; 142 s : 45.2 %→29.2 % ; 178 s : 27.0 %→0.6 % ; 197 s : 0.0 %→26.6 % ; 210 s : 22.8 %→1.4 % ; 218 s : 10.5 %→1.5 % ; 240 s : 8.0 %→27.8 % ; 248 s : 17.2 %→35.5 % ; 255 s : 36.3 %→5.7 % ; 281 s : 0.1 %→7.7 % ; 309 s : 1.5 %→13.2 % ; 322 s : 10.4 %→0.5 % ; 335 s : 6.3 %→20.4 % ; 347 s : 31.7 %→1.0 % ; 358 s : 5.7 %→0.0 %
émetteur (bilan_historique) : 374.6 s d'émission (0.0 s de pause), brut affiché 120055.6 octet/s (117.24 Kio/s), 44616 présentations, 337 rafraîchissements manqués, 163 en retard
  hypothèse : bilan historique vorqalux-tx : géométrie P0 supposée (96 octets par mot de code), paquets par type inconnus
rapprochement (aucun, décalage - s, incertitude - s) : recouvrement - s, brut reçu correct / affiché -, utile / affiché - ; non aligné : 1.275 / 0.0944 ; aucun recalage possible (ni --offset-s, ni UTC des deux côtés) : seuls les rapports des débits moyens de deux fenêtres non alignées sont donnés
  voie B : 460.7 captures valides/s pour 178.7 paquets affichés/s = 2.578 capture(s) valide(s) par paquet affiché
  voie H : 401.5 captures valides/s pour 357.3 paquets affichés/s = 1.124 capture(s) valide(s) par paquet affiché
  voie V : 418.8 captures valides/s pour 357.3 paquets affichés/s = 1.172 capture(s) valide(s) par paquet affiché
  voie D : 406.2 captures valides/s pour 357.3 paquets affichés/s = 1.137 capture(s) valide(s) par paquet affiché
  (captures valides par paquet affiché, recaptures comprises (un état est photographié plusieurs fois) : ce n'est PAS un taux de réception par paquet émis ; une perte par paquet émis exige l'identité des paquets reçus (hors contrat v1))
avertissement : aucune ligne tiles : pas de pertes par tuile ni par rangée
avertissement : traces sans objet funnel (format 0.1.0) : repli sur les champs historiques ; fragments, décodage et verrouillage non disponibles (null)
```

### 3.1 Confrontation aux faits établis

| Fait | Rapports | Calculé par l'outil **[MESURE]** | Écart |
|---|---|---|---|
| Chunks, statut | 16, PASS (M3 essai 2) | 16, PASS, 4 194 304 octets optiques | aucun |
| Instants des chunks (axe de la trace 1) | 57 57 57 60 88 89 89 124 147 147 176 221 221 236 261 364 (M4 §2.4) | 3@57,0 4@60,0 5@87,6 7@88,6 8@123,7 10@147,1 11@175,6 13@221,2 14@236,5 15@260,9 16@363,0 | 16/16 : 363,0 s contre 364 s |
| Attente 15/16 → 16/16 | ≈ 103 s (addendum ; M4 §4 : 260,9 → 363,8 s) | 102,1 s (encadrement 101,9 à 103,1 s), 28,2 % du temps écoulé | −0,8 s |
| Débit moyen | 11,3 Kio/s (addendum : 4 096 Kio / 363 s) | 11,32 Kio/s jusqu'au dernier chunk (361,9 s depuis le premier relevé) ; 10,73 Kio/s sur 381,9 s jusqu'au dernier relevé | aucun au dixième |
| Période sans symbole nouveau | « 70 s consécutives (6 311 symboles uniques de t = 166 s à t = 230 s) » (M3 essai 2) | 76,4 s, de 260,9 à 337,3 s (trace 2 : 159,48 → 235,92 s), chunks 15 → 15 | +6,4 s |
| Paquets valides pendant cette période | « 540 paquets valides par voie et par seconde » | 142 559 en 76,4 s, soit 1 865,1 /s toutes voies (≈ 466 par voie) | voir ci-dessous |
| Taux d'échec par capture avant l'arrêt | 1,2 % (B), 6,8 % (H), 5,1 % (V), 3,5 % (D) | segment 0 : 1,2 % ; 6,8 % ; 5,1 % ; 3,5 % | aucun |
| Verrouillage, trace 1 | « après 4,35 s » | `time_to_lock_ms` 4 354 ; ligne `lock` à 5,37 s du début de la trace | la ligne `lock` est datée à son écriture |

Écarts expliqués :

- **16/16 à 363,0 s au lieu de 363,8 s** : l'outil retient la ligne `complete` (261,606 s dans
  la trace 2, instant où le récepteur a écrit la fin) ; M4 la première ligne `progress` à
  16 chunks (262,393 s). Même trace, convention différente ; l'encadrement de l'attente
  (101,9 à 103,1 s) contient les deux lectures.
- **76,4 s sans symbole nouveau au lieu de « 70 s »** : `unique_symbols` vaut 6 311 sur tous les
  relevés de 159,48 s à 235,92 s de la trace 2 (vérifié aussi par un script de lecture
  indépendant) ; le rapport d'essai arrondissait à « 166 s à 230 s ». La période commence au
  relevé où le 15ᵉ chunk est vérifié. Le fait établi (longue période sans symbole nouveau
  alors que les paquets valides arrivent, chunk 15/16) est retrouvé ; sa durée était
  sous-estimée. Taux d'échec RS + CRC par capture sur la période : 4,0 % (5 910 échecs sur
  148 469 tentatives) : l'outil écrit « rediffusion de données déjà reçues […] probable (queue
  d'ordonnancement), non établie sans journal de l'émetteur ». Cela décrit la période
  elle-même (l'attente de la revisite) ; sa cause, selon `M4_etude_fragments.md` §4 (une
  visite du bloc 7 rendue incomplète par des pertes optiques avant la période), n'est pas
  visible dans les seuls compteurs de la période. La période de 236,5 à 245,7 s (21,0 %
  d'échecs) reçoit l'interprétation prudente : des fragments nouveaux affichés puis perdus
  ne peuvent pas être exclus.
- **Paquets valides pendant la période** : 1 865 /s toutes voies ; la mention « 540 par voie »
  désigne la phase stable (18 tuiles × 30 i/s). Pendant cette période, l'outil liste des
  changements de régime de pertes (240, 248, 255 s de l'axe commun : 8,0 % → 27,8 %,
  17,2 % → 35,5 %, 36,3 % → 5,7 % par capture).
- **Bilan émetteur historique, sans UTC** : aucun recalage n'est possible (`method = aucun`) ;
  seuls les rapports des moyennes de deux fenêtres non alignées sont donnés : brut reçu correct
  / affiché 1,275, utile / affiché 0,0944. Le rapport > 1 vient des recaptures (2,578 captures
  valides de B par paquet affiché).
- Sans `--rx-offset-s` (commande identique sans ces options) : traces enchaînées sans écart
  (avertissement), même attente finale (102,1 s), 11,06 Kio/s sur 370,2 s observées et
  11,69 Kio/s jusqu'au dernier chunk (350,3 s) : l'écart entre les traces n'étant pas compté.

Ce que ces traces 0.1.0 ne donnent pas : fragments nouveaux / doublons / inutiles, rendements de
remise, de nouveauté, de décodage, verrouillage par image, pertes par tuile (aucune ligne
`tiles`), perte par paquet émis : `null`.

## 4. Exemple de simulation **[SIMULATION]**

Fichier de 300 000 octets pseudo-aléatoires (Python `random.seed(5)`, SHA-256
`151c1389…5b1e`), 2 chunks :

```
vorqalux sim f.bin --store store --preset typical --screen 960x540 --resolution 960x540 \
    --lanes bhvd --trace rx.jsonl --tx-report tx.json --tx-log txlog.jsonl --progress 1 --seed 7
vorqalux analyze-trace rx.jsonl --tx tx.json --txlog txlog.jsonl --window 10 --csv w.csv
```

`sim` : PASS, SHA-256 identique. Sortie de l'analyse **[SIMULATION]** (canal `typical` de
`vq-sim` sur un capteur de 960 × 540 : les voies de détail y sont presque illisibles ; c'est un
cas de démonstration, pas une prédiction), régénérée avec le code corrigé (§7) ; le fichier
d'entrée est reproduit par `random.seed(5)` puis `random.getrandbits(8)` octet par octet
(SHA-256 vérifié) :

```
[SIMULATION] SIMULATION : aucune mesure physique ; débits sur l'horloge de la simulation
trace 0 rx.jsonl : 667 lignes, 111 relevés (111 avec entonnoir), 0 invalides, 0 trop longues, 0 événements inconnus, 0 hors bornes, 0 relevés mal datés
segment 0 (rx.jsonl, run optical-sim-7-17644-18ed89386f8d0590) : horloge sim_time_ns, placement origine (décalage 0.000 s), 109.3 s observées, 111 relevés, base funnel, statut PASS, chunks 2 ; premier accrochage 0.00 s après le début (time_to_lock_ms -)
[SIMULATION] entonnoir global (109.3 s observées, somme des segments) :
  brut affiché (émetteur)            120986.3 octet/s      118.15 Kio/s  
  brut reçu correct                   68771.0 octet/s       67.16 Kio/s  rendement RS 53.1 % ; verrouillage 100.0 %
  corrigé (60 o, CRC compris)         42981.9 octet/s       41.97 Kio/s  remise 100.0 %
  fragments nouveaux                   5104.1 octet/s        4.98 Kio/s  nouveauté 22.3 %
  fragments doublons                  14205.6 octet/s       13.87 Kio/s  
  fragments inutiles                   3614.0 octet/s        3.53 Kio/s  
  symboles/s : nouveaux 18.75, doublons 0.00, inutiles 0.00 ; rendement symboles 100.0 %, décodage 100.0 %
  utile final (Merkle, optique)         2744.5 octet/s        2.68 Kio/s  utile/nouveaux 53.8 % ; global 4.0 %
  bout en bout : 300000 octets optiques en 109.3 s = 2744.5 octet/s (2.68 Kio/s)
  jusqu'au dernier chunk : 109.3 s, 2744.5 octet/s (2.68 Kio/s)
[SIMULATION] temps : observé 109.3 s ; accroché 109.3 s (100.0 %), pas d'écran 0.0 s (0.0 %), sans image 0.0 s (0.0 %), pause 0.0 s (0.0 %), terminé 0.0 s (0.0 %) ; avant le premier relevé 0.0 s
  méthode : accroché = part des images démodulées verrouillées (Δphy_frames_locked / Δphy_frames_demodulated) ; sans image = Δphy_frames_seen nul ; terminé = après complete
[SIMULATION] périodes sans symbole nouveau avec paquets valides (≥ 5 s) : 1 période(s), 11.0 s au total, la plus longue 11.0 s
  segment 0 de 49.0 à 60.0 s (11.0 s) : 6602 paquets valides (599.6 /s), chunks 1→1 ; fragments nouveaux sans symbole nouveau : symboles incomplets (fragments manquants) ou recaptures après éviction
[SIMULATION] chunks : 2 au total (transfert complet) ; avant-dernier à 49.0 s, dernier à 109.3 s : attente 60.3 s (entre 60.0 et 61.3 s), 55.2 % du temps écoulé ; instants = premiers relevés où le palier est atteint (résolution : intervalle entre relevés)
  instants (chunks@s) : 1@49.0 2@109.3
[SIMULATION] pertes par voie (taux d'échec RS + CRC par CAPTURE de tuile (une tentative par tuile d'image verrouillée), pas par paquet émis : un état affiché est photographié plusieurs fois) :
  voie B : 56689 captures valides, 1649 échecs (2.8 %) ; 56689 captures valides en 109.3 s de transfert hors pause = 518.6 captures valides/s ; 14 s au-dessus de 10.0 % (8 période(s))
  voie H : 9680 captures valides, 33932 échecs (77.8 %) ; 9680 captures valides en 109.3 s de transfert hors pause = 88.6 captures valides/s ; 109 s au-dessus de 10.0 % (1 période(s))
  voie V : 11906 captures valides, 29268 échecs (71.1 %) ; 11906 captures valides en 109.3 s de transfert hors pause = 108.9 captures valides/s ; 109 s au-dessus de 10.0 % (1 période(s))
  voie D : 30 captures valides, 4376 échecs (99.3 %) ; 30 captures valides en 109.3 s de transfert hors pause = 0.3 captures valides/s ; 109 s au-dessus de 10.0 % (1 période(s))
  changements de régime : 30 s : 55.2 %→48.5 % ; 55 s : 49.2 %→56.3 % ; 68 s : 51.9 %→35.1 % ; 85 s : 33.6 %→50.6 %
[SIMULATION] rangée de tuiles 0 : échec 47.7 % (B 1.7 % H 82.4 % V 76.0 % D 99.8 %), SNR faible 25.7 %
[SIMULATION] rangée de tuiles 1 : échec 47.8 % (B 2.1 % H 79.3 % V 71.7 % D 99.2 %), SNR faible 21.3 %
[SIMULATION] rangée de tuiles 2 : échec 44.8 % (B 2.1 % H 72.5 % V 65.9 % D 99.0 %), SNR faible 20.5 %
émetteur (emission, simulation) : 109.3 s d'émission (0.0 s de pause), brut affiché 120986.3 octet/s (118.15 Kio/s), 6561 présentations, 0 rafraîchissements manqués, 0 en retard
rapprochement (simulation, décalage -0.002 s, incertitude 0.000 s) : recouvrement 109.3 s, brut reçu correct / affiché 0.570, utile / affiché 0.0227 ; non aligné : - / - ; recouvrement = intervalles du récepteur (hors fin de transfert) inclus dans la fenêtre d'émission recalée ; incertitude du recalage 0 s ; débit affiché pris au journal par présentation
  voie B : 518.6 captures valides/s pour 180.1 paquets affichés/s = 2.879 capture(s) valide(s) par paquet affiché
  voie H : 88.6 captures valides/s pour 360.1 paquets affichés/s = 0.246 capture(s) valide(s) par paquet affiché
  voie V : 108.9 captures valides/s pour 360.1 paquets affichés/s = 0.303 capture(s) valide(s) par paquet affiché
  voie D : 0.3 captures valides/s pour 360.1 paquets affichés/s = 0.001 capture(s) valide(s) par paquet affiché
  (captures valides par paquet affiché, recaptures comprises (un état est photographié plusieurs fois) : ce n'est PAS un taux de réception par paquet émis ; une perte par paquet émis exige l'identité des paquets reçus (hors contrat v1))
  fragments nouveaux / paquets utiles affichés : 0.127 (fragments nouveaux (récepteur, toutes traces) / paquets de manifeste et de données affichés (émetteur, toute l'émission) : borne de la part des paquets utiles affichés reçus au moins une fois, valable si les deux fenêtres coïncident ; sur-estimée par les recaptures après éviction, sous-estimée par les réémissions d'un même fragment)
journal émetteur : 4 changement(s) de régime, 0 à moins de 1.00 s d'un rafraîchissement manqué (attendu par hasard : 0.00), 0 instant(s) de manque ; corrélation temporelle simple entre rafraîchissements manqués de l'émetteur et changements de régime de pertes du récepteur ; horloges des deux appareils NON synchronisées : recalage par un décalage annoncé (method, offset_s, uncertainty_s) ; une coïncidence n'établit pas une cause
```

Lecture **[SIMULATION]** : l'entonnoir sépare ce que le débit utile seul cachait ; 118,15 Kio/s
affichés, 67,16 Kio/s reçus corrects (rendement RS 53,1 % : voies H, V, D en échec à 71 à 99 %
par capture), 41,97 Kio/s corrigés, 4,98 Kio/s de fragments nouveaux (nouveauté 22,3 % :
48 525 doublons et 12 345 fragments pour un chunk déjà vérifié sur 78 305 remis), 2,68 Kio/s
utiles (53,8 % des fragments nouveaux). La période de 11 s sans symbole nouveau (49 → 60 s) a
des fragments nouveaux : symboles incomplets, pas une queue d'ordonnancement. Par voie, la
somme des captures valides (56 689 + 9 680 + 11 906 + 30 = 78 305) égale `phy_packets_valid`
de l'entonnoir depuis la correction du défaut 4 (avant : B 55 987, H 9 579, V 11 739, D 30,
soit 77 335).

Fenêtres de 10 s (CSV) : `utile_final` progresse par chunk (26 188 octet/s dans la fenêtre
39–49 s où le chunk 1 est vérifié, 0 dans les fenêtres sans chunk) : débit en marches, conforme
au contrat §5 ; seul le global a un sens de débit soutenu.

### 4.1 Invariants vérifiés sur une simulation

Test `sim_trace_and_tx_report_satisfy_funnel_invariants` **[TEST, SIMULATION]** (préréglage
`ideal`, 270 000 octets, 2 chunks) :

- I1, I2, I4, I5, I6 (égalité : la CLI remet tous les paquets), I7 (égalité), I9, I10 sur la
  trace ; partitions du bilan `emission` (paquets = états × 18 = manifeste + données +
  bourrage ; données = fragments source + réparation ; octets = paquets × 96) ; journal : une
  ligne `present` par présentation, même total de paquets que le bilan.
- `utile_final × durée = taille du fichier` à 10⁻⁶ près (relevé initial à l'instant 0, dernier
  relevé à la vérification du dernier chunk, aucun octet repris).
- `nouveaux ≤ corrigé ≤ brut reçu correct` : **toujours vrai** (fragments ⊂ paquets remis ;
  32 < 60 < 96 octets).
- `brut reçu correct ≤ brut affiché` : **faux avec recaptures**. Même configuration lancée à la
  main (270 000 octets, Python `random.seed(6)`) : brut reçu correct / affiché = 1,730 sur le
  recouvrement recalé ; captures valides par paquet affiché B 3,000, H/V/D 1,500 (2,996 et
  1,498 avant la correction du défaut 4, §7) ;
  207 644,8 octet/s reçus corrects pour 121 126,2 affichés **[SIMULATION]**. Le test exige
  `brut reçu > affiché`. La comparaison qui garde un sens porte sur les paquets distincts :
  fragments nouveaux / paquets utiles affichés = 0,536 ≤ 1 **[SIMULATION]**.
- `utile_final ≤ nouveaux` ; rendements dans [0, 1] ; `rendement_remise = 1`.

## 5. Tests et vérifications

Répertoire de construction `D:/dev/VORQALUX/.target/wf-instr-cli` :

- `cargo fmt -p vorqalux -- --check` : aucun écart.
- `cargo clippy -p vorqalux --all-targets -- -D warnings` : aucun avertissement.
- `cargo test -p vorqalux` (après les corrections du §7) : 55 réussis, 0 échec, 6 ignorés
  (ignorés existants : volume, longues durées) ; unitaires 16, `analyze_frames` 3,
  `analyze_trace` 10, `cli_commands` 8, `manifest_refusal` 1, `t05_optical` 3,
  `t06_no_network` 4, `t07_resume` 4, `t08_async` 1, `t14_adversarial` 5.

| Test (`apps/cli/tests/analyze_trace.rs`) | Contenu |
|---|---|
| `sim_trace_and_tx_report_satisfy_funnel_invariants` | (a) §4.1 |
| `real_trial2_traces_reproduce_established_facts` | (b) traces réelles de l'essai 2 : 16 chunks, PASS, 4 194 304 octets optiques, attente 95–110 s, 15/16 à 260,9 ± 0,5 s, plus longue période sans symbole nouveau ≥ 60 s au chunk 15/16 avec plus de 1 000 paquets valides/s, champs non mesurés à `null`, 11,3 ± 0,2 Kio/s jusqu'au dernier chunk, `method = aucun` avec le bilan historique, enchaînement sans écart signalé sans `--rx-offset-s` |
| `corrupted_inputs_are_counted_not_fatal` | (c) JSON invalide, types faux, octets binaires, ligne de 2 Mio, relevé qui recule, compteurs à `u64::MAX` puis qui reculent, tuiles hors bornes, tableau de mauvaise longueur ; fichier sans relevé (code 1), fichier absent (1), bilan illisible ou non reconnu (64), journal corrompu (lignes comptées), options hors domaine (64) ; aucun débit négatif ni non fini |
| `utc_chaining_pause_and_txlog_correlation` | trace écrite à la main : placement UTC de deux traces (+90 s), recalage UTC d'un bilan `emission` (0,5 s, incertitude 1 s), pause de 2 s, période sans symbole nouveau 10 → 30 s traversant la pause, chunk repris non compté, attente 85 s, changement de régime de pertes à 15 s rapproché d'un rafraîchissement manqué à 15,9 s, débit affiché par seconde du journal |
| `logical_and_decode_frames_traces_carry_the_funnel` | `logical` : entonnoir à PHY `null`, `utile × durée = taille` ; `decode-frames` : PHY rempli (`phy_frames_seen` = images décodées + illisibles), lignes `tiles`, horloge des images, `rendement_rs = 1` |
| `resume_after_first_sample_keeps_global_useful_rate` | §7, défaut 1 |
| `long_trace_analysis_is_not_quadratic` | §7, défaut 2 |
| `stall_interpretation_depends_on_rs_failure_rate` | §7, défaut 3 |
| `optical_sim_first_lane_point_is_counted` | §7, défaut 4 (et assertion Σ voies = `phy_packets_valid` ajoutée au test (a)) |
| `lane_rate_excludes_captures_after_completion` | §7, défaut 5 |

Tests unitaires du module : UTC (refus des formats invalides), jours civils, lecteur de lignes
borné, équivalence avec `Funnel::rates_since`, index des pauses (`pause_index_matches_direct_overlap`).

## 6. Limites

- **Traces 0.1.0** : base `historique` seulement (§2.1) ; doublons de symboles sans le tampon
  avant manifeste ; partage optique / repris connu par `optical_verified_bytes` (Android)
  seulement. `utc = null` dans ces traces : le placement des deux traces vient du rapport M4
  (`--rx-offset-s`), il n'est pas mesuré par l'outil.
- **Recaptures** : `brut_recu_correct` et `corrige` comptent chaque capture ; aucun débit du
  récepteur n'est une perte par paquet émis (contrat §5) ; « captures valides par paquet
  affiché » peut dépasser 1. La perte par paquet émis exige l'identité des paquets reçus (hors
  contrat v1).
- **Rapprochement** : sans UTC ni `--offset-s`, aucun recouvrement n'est calculé. Avec le seul
  bilan (sans journal), le débit affiché sur le recouvrement suppose une émission stationnaire
  (`affiche_suppose_stationnaire = true`). La corrélation avec les rafraîchissements manqués est
  une coïncidence temporelle à la tolérance près ; les horloges des deux appareils ne sont pas
  synchronisées.
- **Résolution** : relevés ≈ 1 par seconde (Android) ou toutes les `--progress` secondes (CLI) ;
  instants et durées sont encadrés par les relevés voisins.
- **États** : sans étage PHY, « accroché » = intervalle avec au moins un paquet valide (méthode
  écrite dans la sortie).
- **Voies de `sim`** : `packets_valid` des lignes `progress` par voie est un incrément (cumul
  dans la trace Android) ; l'outil le reconnaît par `mode = "optical-sim"` et compte le premier
  point depuis l'origine du segment. Une trace `sim` antérieure à la correction n'a pas de
  lignes par voie finales : les captures entre la dernière ligne `progress` et `complete` y
  manquent (576 sur 52 488 dans l'exemple `ideal` du §7).
- **Reprise et `utile_final`** : une reprise par-dessus une session déjà ouverte dans la même
  trace laisse l'intervalle, donc le global et le bout en bout, à `null` (octets prouvés par
  l'ancienne session dans l'intervalle inconnus). Le cas du récepteur Android (trace démarrée
  avant le manifeste) est couvert.
- **Interprétation des périodes sans symbole nouveau** : le seuil « taux d'échec faible » est
  `--loss-threshold` ; même sous ce seuil, des états jamais capturés (images non verrouillées,
  rafraîchissements manqués) ne laissent aucune trace côté récepteur : la queue
  d'ordonnancement reste une hypothèse tant que le journal de l'émetteur n'est pas rapproché.
- **Profils denses** : `nouveaux_octet_s` et `doublons_octet_s` reposent sur les fragments V1 ;
  un profil à symboles entiers exigera une extension du contrat. Géométrie : celle du bilan
  émetteur s'il la donne, sinon P0.
- **Bornes** : 64 traces, 2 Gio lus par trace, lignes ≤ 1 Mio, 200 000 relevés, 1 000 000 de
  points par voie, 100 000 événements, 256 segments ; au-delà, lignes comptées « hors bornes ».
  Temps de calcul quasi linéaire (O(n log n)) jusqu'à ces bornes (§7, défaut 2).
- **Simulation** : rafraîchissements manqués, retards et sous-alimentations de l'émetteur simulé
  valent 0 par construction ; les répétitions d'image du modèle d'écran (`repeat_prob`) sont un
  effet du canal, invisible de l'émetteur. Débits de `sim` sur l'horloge simulée.
- **Matériel** : aucun nouvel essai ; **NOT RUN**. Aucune trace Android à objet `funnel` (lot
  FFI) n'a encore été produite sur appareil ; sa lecture repose sur le format partagé et les
  tests de simulation.

## 7. Corrections après relecture

Relecture adverse : 2 défauts majeurs, 3 mineurs. Chacun a été vérifié, reproduit par un test
qui échouait avant la correction, puis corrigé. Binaire « avant » : copie du binaire du lot
avant toute modification. Répertoire de construction `D:/dev/VORQALUX/.target/wf-instr-cli`.
Fichiers temporaires sous `D:/dev/VORQALUX/work/instr/corr-analyse/`.

### Défaut 1 (majeur, fondé) : `utile_final` global à `null` après une reprise en cours de trace

- **Cause** : le global d'un segment (et de chaque fenêtre) était un seul Δ du premier au
  dernier relevé. Or `sessions_resumed` change dans cet intervalle, et la règle 1 du contrat
  rend alors `null` pour `optical_bytes`. Remplacer ce Δ par une simple somme des intervalles
  ne suffit pas : l'intervalle de la reprise reste `null`, et la somme aussi.
- **Correction** (`trace_analysis.rs`) :
  - `Counts::span` : les octets optiques deviennent la somme des intervalles consécutifs, et à
    défaut le Δ premier → dernier. Les compteurs cumulés gardent le Δ.
  - `funnel_optical_bytes` complète la règle du contrat. S'il n'y avait aucune session au relevé
    antérieur et qu'il y en a une seule au relevé postérieur, les octets optiques de
    l'intervalle valent `bytes_verified_optical` du relevé postérieur. C'est exact, puisque la
    session n'existait pas avant l'intervalle.
  - Une reprise par-dessus une session déjà ouverte reste `null`, jamais 0.
  - `crates/rx` n'est pas modifié.
- **Test** : `resume_after_first_sample_keeps_global_useful_rate`. Avant la correction, il
  échoue sur `global_comptes.optical_bytes` : `left: Null`, `right: 2359296`. Après, il passe.
  Il vérifie aussi le bout en bout, la somme des fenêtres, l'intervalle de la reprise à 0, et le
  cas d'une reprise sur une session ouverte (`null`).
- **Trace du relecteur** (`resume_mid.jsonl`) **[simulation logique écrite à la main]** :
  - avant : « utile final - octet/s ; bout en bout : - octets optiques en 91.0 s » ;
  - après : « 25926.3 octet/s (25.32 Kio/s) ; bout en bout : 2359296 octets optiques en 91.0 s ».
- **Essai 2** : aucun changement de chiffre. La base historique y donnait déjà les mêmes
  valeurs, ce qui a été vérifié par une comparaison champ par champ des sorties JSON avant et
  après.

### Défaut 2 (majeur, fondé) : temps de calcul quadratique sous les bornes

- **Causes** : celles du relecteur, plus une que la relecture n'avait pas relevée.
  - `finished_at` relisait `samples[..=i]` à chaque intervalle (états, rapprochement).
  - `lane_losses` relisait les relevés à chaque point de voie (`take_while`).
  - Cause supplémentaire : le chevauchement avec les pauses parcourait toutes les pauses à
    chaque intervalle et à chaque point de voie. Avec 50 000 pauses (borne de 100 000
    événements), cela fait encore O(n × P).
- **Correction** :
  - `Segment::finished_index` et `finished_t` sont calculés une fois par segment. « Terminé »
    devient `i > fin_idx` pour les relevés, `a.t ≥ t_fin` pour les points de voie : c'est la
    même définition qu'avant.
  - `PauseIndex` fusionne et trie les pauses et précalcule des sommes préfixes : chaque requête
    se fait en O(log P).
  - Résultat : O(n log n) en tout.
- **Test** : `long_trace_analysis_is_not_quadratic`.
  - Entrée : 200 000 relevés (= `MAX_SAMPLES`), 200 000 points de voie B et 40 000 pauses, soit
    48 297 784 octets. Seuil : 30 s.
  - **Avant : 150,19 s**, échec (« analyse en 150.2 s : temps de calcul non linéaire »).
  - **Après : 4,02 s**. Les deux mesures sont faites par le test lui-même, profil `dev` optimisé.
- **Test unitaire** : `pause_index_matches_direct_overlap`. Il vérifie l'équivalence avec le
  parcours direct, ainsi que la neutralisation des chevauchements et des intervalles vides ou
  non finis.
- **Essai 2** : sorties numériques identiques.

### Défaut 3 (mineur, fondé) : « pas une perte optique » affirmé sans condition

- **Correction** (`make_stall`) :
  - Chaque période porte désormais `tentatives_rs`, `echecs_rs` et `taux_echec_rs`. Les échecs
    viennent de `rs_failures`, ou de tentatives − valides ; en base historique, les tentatives
    sont valides + échecs.
  - Sans fragment nouveau (ou sans entonnoir), le texte dépend du taux d'échec :
    - taux ≤ `--loss-threshold` : « rediffusion […] probable (queue d'ordonnancement), non
      établie sans journal de l'émetteur » ;
    - taux plus élevé, ou inconnu : « des fragments nouveaux affichés puis perdus optiquement ne
      peuvent pas être exclus ».
  - La formule « pas une perte optique » n'existe plus.
  - L'option proposée par le relecteur, « états affichés sans (bloc, ESI) nouveaux » d'après le
    journal recalé, n'est pas réalisable : le journal `present` du contrat donne `slot_first` et
    `packets` par voie, pas les (bloc, ESI). Ce point reste ouvert.
- **Test** : `stall_interpretation_depends_on_rs_failure_rate`. Avant la correction, il échoue
  car `taux_echec_rs` est absent (`nombre attendu : null`). Après, il passe : la période à 95 %
  d'échecs reçoit l'interprétation prudente, celle à 1 % l'interprétation « probable ».
- **Trace du relecteur** (`lossy_stall.jsonl`), sortie après correction : « aucun fragment
  nouveau reçu ; taux d'échec RS élevé (95.0 %) : sans journal de l'émetteur, des fragments
  nouveaux affichés puis perdus optiquement ne peuvent pas être exclus ».
- **Essai 2 [MESURE]** (§3) : périodes à 5,4 %, 21,0 %, 4,0 % et 2,6 % d'échecs. La période de
  236,5 à 245,7 s reçoit l'interprétation prudente. La lecture de la longue période est
  détaillée au §3.1.

### Défaut 4 (mineur, fondé) : premier intervalle par voie omis dans les traces de `sim`

- **Correction côté analyse** : en mode incrémental (`optical-sim`), le premier point compte
  depuis l'origine du segment, par un intervalle virtuel depuis un point nul.
- **Correction côté `sim.rs`** : la trace gagne des lignes par voie à 0 avec le relevé initial,
  et des lignes par voie finales juste avant `complete` / `fail`. La seconde cause, que la
  relecture n'avait pas relevée, était que les captures entre la dernière ligne `progress` et
  la fin n'apparaissaient dans aucune ligne par voie. Ces lignes sont des ajouts : aucun champ
  n'est retiré ni renommé.
- **Tests** :
  - `optical_sim_first_lane_point_is_counted` : 200 avant la correction au lieu de 300 ; passe
    après.
  - Le test (a) gagne l'assertion Σ voies = `phy_packets_valid` = valeur de la ligne finale.
    Avant : `left: 49680`, `right: 52488`. Après : elle passe.
- **Simulation `ideal`, 270 000 octets** (`random.seed(6)`) **[SIMULATION]** :

  | Analyseur | Trace `sim` | Σ voies | `phy_packets_valid` |
  |---|---|---|---|
  | ancien | ancienne | 49 680 | 52 488 |
  | nouveau | ancienne | 51 912 | 52 488 (il manque 576 captures, la fin) |
  | nouveau | nouvelle | 52 488 | 52 488 |

  - Voie B : 13 122 captures, 540,7 /s.
  - Captures valides par paquet affiché : B 3,000, H/V/D 1,500, contre 2,996 et 1,498 avant.
  - Inchangés : brut reçu correct / affiché 1,730 ; 207 644,8 octet/s ; fragments nouveaux /
    paquets utiles affichés 0,536.
- **Exemple `typical`** (§4) : les totaux du rapport étaient sous-estimés. B passe de 55 987 à
  56 689 ; Σ voies passe de 77 335 à 78 305, qui égale `phy_packets_valid`.

### Défaut 5 (mineur, fondé) : numérateur et dénominateur de `captures_valides_par_s` sur des bases différentes

- **Correction** :
  - Nouveaux champs (ajouts) : `captures_valides_observees`, qui compte les captures des seuls
    intervalles comptés dans la durée observée (hors fin de transfert), et `secondes_observees`.
  - `captures_valides_par_s` vaut désormais `captures_valides_observees / secondes_observees`.
  - `captures_valides` garde le total brut.
  - En pause, le récepteur ne démodule pas ; la pause est déjà retirée de la durée.
- **Test** : `lane_rate_excludes_captures_after_completion`. Une voie capture 100 /s pendant
  10 s, et le transfert finit à 5 s. Le même fichier passé aux deux binaires donne :
  - avant : « 1000 captures valides, […] 200.0 captures valides/s » ;
  - après : « 1000 captures valides […] ; 500 captures valides en 5.0 s de transfert hors
    pause = 100.0 captures valides/s ».
- **Essai 2 [MESURE]** : aucun effet. Les captures observées égalent les captures totales sur
  les 4 voies, avec 349,9 s observées ; les taux restent 460,7, 401,5, 418,8 et 406,2 /s.

### Vérifications finales

Voir le §5 : fmt sans écart, clippy `-D warnings` sans avertissement, `cargo test -p vorqalux`
à 55 réussis, 0 échec et 6 ignorés.

- **Fins de ligne conservées** : CRLF pour `apps/cli/README.md`, LF pour `trace_analysis.rs`,
  `sim.rs`, `tests/analyze_trace.rs` et ce rapport.
- **Essai matériel** (téléphone, écran) : **NOT RUN**.

## 8. Raccords entre lots (2026-12-02)

Lot de clôture de l'instrumentation, à partir du commit `235c5ff` (« Instrumentation de bout en
bout »). Périmètre : `apps/cli/**`, `docs/TRACE_FUNNEL.md`, ce rapport. `apps/desktop`,
`crates/ffi`, `crates/rx` et `apps/android` ne sont pas modifiés (lecture seule). Répertoire de
construction `D:/dev/VORQALUX/.target/wf-cloture` ; fichiers de travail hors dépôt sous
`D:/dev/VORQALUX/work/cloture/`. Nature des chiffres : **[TEST]** test automatique,
**[SIMULATION]** chaîne simulée (aucune mesure physique), **[MESURE]** traces matérielles de
l'essai 2 déjà au dépôt. Tout essai matériel (téléphone, écran) : **NOT RUN**.

### 8.1 Contrat (`docs/TRACE_FUNNEL.md`) mis en accord avec le code

Chaque point a été vérifié dans le code avant d'être écrit.

| Écart | Code qui fait foi | Contrat corrigé |
|---|---|---|
| (a) `interval_ns` de la première ligne `present` | `txlog.rs`, `PresentOut` (`skip_serializing_if`) : absent | §6.2 : absent (ni `null`, ni 0) |
| (b) `presentation` / `logical` ; champs de `states[]` et de la ligne | `txlog.rs`, `PresentOut`, `StateOut` ; `emission.rs`, `PresentRecord` | §6.2 : `presentation` = rang réel, `logical` = n ; `underflow`, `state_index`, `work_ns` ; `manifest`, `data`, `idle`, `source`, `repair`, `symbols_source`, `symbols_repair`, `first_data`, `last_data` ; champs de la ligne `start` |
| (c) émissions et ajouts de l'objet `emission` | `emission.rs`, `Emission`, `LaneEmission` ; `txlog.rs`, `TxLogTarget` | §6.2 : `symbols_source`, `fragments_source`, `source_emise_octet_s` comptent des émissions ; `active_s`, débits, `symbols_source_distinct`, `source_distincte_emise_octet_s`, `logical_presentations`, `nominal_hz`, `clock`, `missed_refreshes_method`, `nature`, `source`, `journal_truncated`, `states_prolonged_underflow` ; `--txlog-max-mb` |
| (d) heures UTC en simulation | `offscreen.rs` (aucune ancre), `StartLine::new(…, None, …)` | §6.2 : `utc_start`, `utc_end`, `utc_ref` à `null` en simulation |
| (e) récepteur | `rxcore.rs` (`on_new_session` réarme `complete` / `fail`), `funnel.rs` (`FunnelHistory`, `FunnelRatesView`, `PacketWindow`), `snapshot.rs` | §6.1.1 une ligne `complete` par session ; §6.1.2 ligne `packets` ; §6.1.3 `funnel_rates` (`average_since_ms`, `average_until_ms`, base recalée au rattachement, fin figée à la complétion) |
| (f) règle `utile_final` étendue par l'analyse | `trace_analysis.rs`, `funnel_optical_bytes` | §6.3 : cas « aucune session avant, une seule après » propre à l'analyse |

Autres écarts trouvés en comparant champ par champ :

- §7.6 écrivait `rx_window: {first_ns, last_ns}` ; la sortie porte `first_s`, `last_s`,
  `seconds` (axe commun) : corrigé, l'exemple est remplacé par une sortie réelle.
- §6.3 disait `seconds = Δmonotonic_ns` ; l'analyse prend `sim_time_ns` quand tous les relevés le
  portent : corrigé. Méthodes de recalage `simulation` et `aucun` ajoutées.
- `paused_s` : « temps en pause » précisé en « somme des intervalles qui se terminent sur une
  présentation en pause » ; `missed_refreshes` : seulement au-delà de 1,5 période ;
  `phy_low_snr` : images verrouillées seulement (`telemetry.rs`, `record_tiles`).
- §7.4 (objet `emission`) et §7.5 (lignes `present`) : exemples fabriqués remplacés par les
  valeurs réelles de la fixture du §8.2.
- §5 renvoyait la perte par paquet émis « hors contrat v1 » : elle est maintenant définie (§6.4).

Écarts non tranchés (signalés, non corrigés) :

1. Le bilan de l'émetteur simulé de `vorqalux sim` n'a pas les ajouts de `vorqalux-tx`
   (`active_s`, débits, `symbols_source_distinct`, `states_prolonged_underflow`, `nature`) ;
   seul `journal_truncated` (0) a été ajouté. Le contrat le dit (§6.2). Les ajouter demanderait
   de recompter les symboles distincts dans la CLI.
2. Origine des instants du journal dans l'analyse : la première ligne `present` **lue**, alors
   que `--offset-s` et `utc_start` désignent `first_present_ns`. Les deux coïncident sauf si les
   premières lignes sont perdues (file pleine au démarrage, jamais observé). L'analyse signale
   un journal incomplet (lignes perdues ou paquets de données différents de la ligne `end`) mais
   ne recale pas l'origine.
3. La ligne `packets` d'Android est datée à l'**ingestion** : la latence capture → ingestion
   (au plus `backlog_frames` images) n'est ni mesurée ni écrite ; elle doit être incluse à la
   main dans `--offset-uncertainty-s`.

### 8.2 Lecteur du journal réel et fixture

- `PresentLine` (`apps/cli/src/emission.rs`) suit `PresentOut` de `vorqalux-tx` :
  `interval_ns: Option<u64>` (absent de la première ligne à l'écriture comme à la lecture),
  `logical`, `underflow`, `state_index`, `work_ns` ; `PresentState` porte tous les champs de
  `StateOut` (facultatifs à la lecture pour les journaux antérieurs ; voie absente = inconnue,
  et non plus B par défaut).
- L'émetteur simulé de `vorqalux sim` écrit la même forme : `interval_ns` absent de la première
  ligne (il valait 0, valeur fabriquée), comptes par type de chaque état (relus mot par mot),
  `first_data`, `last_data`, `state_index`, `work_ns` à `null`.
- Fixture **[SIMULATION sans écran]** `apps/cli/tests/fixtures/txlog_simulate/` : journal
  (175 197 o, 482 lignes) et bilan réellement produits par `vorqalux-tx` construit depuis
  `235c5ff` (le commit `5eba850`, arrivé pendant ce lot, ne touche que
  `apps/desktop/src/app.rs`, ni le bilan ni le journal) ; commande exacte, empreintes et sortie
  dans son `README.md` :

  ```
  seq -w 1 10000 > echantillon.txt
  vorqalux-tx simulate echantillon.txt --seconds 4 --hz 120 --underflow-every 97 --missed-every 113 --report bilan.json --txlog journal.jsonl
  ```

  Sortie (extrait) : « 480 présentations sur 4,025 s (pause 0,000 s), 475 logiques, 5 prolongées
  faute d'image prête, 4 rafraîchissements manqués estimés », « journal journal.jsonl : 482
  lignes, 175197 o, 0 lignes perdues ».
- Test `tests/txlog_fixture.rs` **[TEST]** : chaque ligne `present` de la fixture est lue par
  `PresentLine` et **restituée à l'identique** (égalité des objets JSON) ; `interval_ns` absent
  de la ligne 0 seulement ; `presentation` = rang ; Σ `data` par voie = `packets_data` de la
  ligne `end` (675, 1 350, 1 350, 1 350) ; `analyze-trace` : 0 ligne invalide, 480
  présentations, 1 sans intervalle, 4 rafraîchissements manqués, `rapprochement.method =
  aucun` (pas d'heure UTC en simulation) ; le journal de `vorqalux sim` a exactement les mêmes
  clés par ligne et par état et se restitue aussi à l'identique.

### 8.3 Perte par paquet émis (`perte_par_paquet_emis`, contrat §6.4)

Code : `apps/cli/src/trace_analysis/packet_loss.rs` ; lecture des lignes `packets` et des états
du journal dans `trace_analysis.rs` ; ligne `packets` de `sim` dans `apps/cli/src/packets.rs`
(copie de `PacketWindow` du récepteur Android, vérifiée sur les cas du test FFI) et `sim.rs`.

- **Par voie et par fenêtre** (`intervalles[]`, au plus 7 200 listées) : `donnees`,
  `distincts`, `premiere_vue` (`data_first_seen`), `recaptures`, `non_classes`, paquets de
  données affichés (`emis`, décalage central) et `pertes = emis − premiere_vue` (peut être
  négatif : état vu dans la fenêtre voisine).
- **Rapprochement** : paquets de données affichés = Σ `data` des états neufs du journal dont
  `t_ns` tombe dans la fenêtre recalée, décalée de `s ∈ [−(u + d), +u]` (`u` incertitude
  déclarée, `d` durée d'un état de la voie). Valeur centrale `s = −d/2` ; bornes exactes par
  suite de fenêtres contiguës (seuls ses deux bords sont ambigus : un paquet émis près d'une
  borne intérieure peut être vu dans la fenêtre suivante sans changer la somme). Seulement sur
  les fenêtres verrouillées (≥ 90 % des images démodulées), hors pause du récepteur et de
  l'émetteur, avant la fin du transfert et couvertes par le journal ; motifs d'exclusion
  comptés. Côté reçus, borne haute = `data_first_seen + data_untracked +` paquets d'états
  réémis à moins de deux fenêtres (même `first_data`).
- **Sans `--txlog`, avec `--tx` recalé** : `methode = bilan_stationnaire` (`packets_data` /
  durée active × durée des fenêtres), sans bornes ni corrélation ; sans recalage ou avec un
  journal sans `data` : `methode = aucune`, taux `null`.
- **Corrélation** : indice de dispersion par blocs de 1 à 64 fenêtres contiguës (bords de
  suite exclus), corrigé de la variance d'attribution aux bornes (estimée par l'opposé de la
  covariance des résidus de deux fenêtres voisines ; des pertes groupées la sous-estiment, ce
  qui penche vers « groupées », jamais vers une indépendance non établie) ; échelle au seuil
  `1 + 3·√(2/blocs)·(1 + part_bord)` le plus serré ; part des blocs sans perte contre
  `(1 − p̂)^n` ; plus longue suite de blocs avec pertes. « Compatible avec des pertes
  indépendantes » seulement si le seuil est ≤ 2 ; perte dont la borne basse est ≤ 0 :
  « aucune perte établie ».
- **Pièges** : B vue ≈ 3 fois par état et les détails ≈ 1,5 fois (`data_first_seen` n'en
  compte qu'une) ; taux bruts jamais tronqués (`hors_domaine` + note + avertissement) ;
  entrées hostiles comptées (`lignes_paquets_invalides`, `voies_paquets_incoherentes`,
  `fenetres_paquets_desordonnees`, `etats_voie_inconnue`, `etats_sans_donnees`) ; bornes de
  200 000 fenêtres et 4 000 000 d'états ; recherche dichotomique dans des sommes préfixes.
- `--offset-uncertainty-s` est désormais repris aussi pour le recalage `simulation` (avant :
  incertitude forcée à 0) ; sans l'option, la sortie est inchangée.

### 8.4 Validation sur une chaîne entièrement simulée à vérité connue

`tests/packet_loss.rs` **[TEST, SIMULATION]** écrit lui-même un journal de l'émetteur (forme
`vorqalux-tx`, 120 Hz, B tenue 100 ms, H/V/D 50 ms, 16 ou 17 paquets de données par état) et une
trace du récepteur (caméra 30 i/s ± 1 ms, latence d'ingestion 20 ms, fenêtres `packets` d'une
seconde calculées comme `PacketWindow`, présentation 0 à 3,0371 s du récepteur, recalage déclaré
± 0,05 s). Chaque paquet émis est perdu (à toutes ses captures) avec la probabilité injectée.
Une pause du récepteur (40,3 → 42,6 s), une pause de l'émetteur (60 → 62 s) et un décrochage
(80 → 83 s) doivent être écartés. Vérité d'une fenêtre : états dont la première capture effective
y est ingérée. Sortie de `cargo test -p vorqalux --test packet_loss -- --nocapture
--test-threads 1` :

| Cas | Voie | Vérité (perdus / affichés) | Analyse : centrale [min, max] | Verdict de corrélation |
|---|---|---|---|---|
| indépendantes, p = 3 %, 100 s | B | 0,02939 (437 / 14 867) | 0,02828 [0,01937 ; 0,03710] | compatible (indice corrigé 0,82 ≤ 1,52, 80 blocs) |
| | H | 0,02943 (874 / 29 699) | 0,02943 [0,02278 ; 0,03605] | compatible (0,72 ≤ 1,51) |
| | V | 0,03111 (924 / 29 699) | 0,03111 [0,02448 ; 0,03772] | compatible (1,14 ≤ 1,47) |
| | D | 0,03057 (908 / 29 699) | 0,03057 [0,02393 ; 0,03719] | compatible (0,90 ≤ 1,47) |
| rafales (0,5 % / 20 %, ≈ 1 s), 200 s | B | 0,03314 | 0,03262 [0,02849 ; 0,03675] | pertes groupées (19,75 > 2, 180 blocs) |
| | H | 0,03234 | 0,03234 [0,02925 ; 0,03544] | pertes groupées (38,36) |
| | V | 0,03261 | 0,03261 [0,02952 ; 0,03571] | pertes groupées (36,84) |
| | D | 0,03401 | 0,03401 [0,03093 ; 0,03711] | pertes groupées (36,32) |

**Dépassé par le §9** pour la colonne « verdict de corrélation ». La validation ci-dessus
reposait sur une caméra à exactement 30 i/s, où l'erreur d'attribution aux bornes est nulle ;
l'indicateur a été refait (§9.1). Les taux et leurs bornes sont inchangés.

Le test exige : vérité dans [min, max] pour chaque voie, écart central < 0,005, largeur < 0,03,
perte injectée dans les bornes à 4 écarts-types près, captures par paquet distinct dans
[2,7 ; 3,3] pour B et [1,3 ; 1,7] pour les détails, au moins 3 voies « compatibles » (cas
indépendant), 4 voies « groupées » (rafales). Autres tests : sans perte injectée, bornes
contenant 0 et taux brut hors domaine signalé ; sans recalage, `methode = aucune` et taux
`null` mais comptes du récepteur présents ; journal sans `data`, `null` ; lignes hostiles
(bornes absentes, nulles, inversées, type faux, voies incohérentes ou répétées, compteurs à
`u64::MAX`, recouvrements, tableau de 5 000 voies) comptées sans panique ; 30 000 fenêtres et
300 000 états analysés en 0,62 s.

### 8.5 Chaîne optique simulée `vorqalux sim` **[SIMULATION]**

Fichiers d'entrée : `seq -w 1 45000 | head -c 270000 > f270k.txt` (SHA-256
`2670c5ed…88bb98`) et `seq -w 1 20000 | head -c 100000 > f100k.txt` (`28bcb772…ae75b`). Les trois
transferts finissent PASS, SHA-256 identique.

```
vorqalux sim f270k.txt --store st_ideal --preset ideal --screen 960x540 --resolution 960x540 --trace rx_ideal.jsonl --tx-report tx_ideal.json --tx-log txlog_ideal.jsonl --progress 1 --seed 7
vorqalux analyze-trace rx_ideal.jsonl --tx tx_ideal.json --txlog txlog_ideal.jsonl --window 10
vorqalux sim f100k.txt --store st_typ --preset typical --screen 960x540 --resolution 960x540 --trace rx_typ.jsonl --tx-report tx_typ.json --tx-log txlog_typ.jsonl --progress 1 --seed 7
vorqalux analyze-trace rx_typ.jsonl --tx tx_typ.json --txlog txlog_typ.jsonl --window 10 --offset-uncertainty-s 0.03
vorqalux sim f270k.txt --store st_fl --preset ideal --loss 0.3 --screen 960x540 --resolution 960x540 --trace rx_fl.jsonl --tx-report tx_fl.json --tx-log txlog_fl.jsonl --progress 1 --seed 7
vorqalux analyze-trace rx_fl.jsonl --tx tx_fl.json --txlog txlog_fl.jsonl --window 10
```

(`--offset-uncertainty-s 0.03` pour `typical` : pose 8,3 ms et lecture 20 ms du capteur simulé,
`crates/sim/src/channel.rs`.) Extraits de sortie, **avant** la correction de l'indicateur de
corrélation. Les lignes « corrélation » sont remplacées au §9.6 ; les autres lignes sont
identiques après correction :

```
[SIMULATION] perte par paquet émis (méthode journal, recalage simulation décalage 0.000 s ± 0.000 s) : 25 fenêtres packets lues, 24 retenues (23.3 s) ; exclues : terminé 0, pause récepteur 0, verrouillage inconnu 0, non verrouillé 0, hors journal 1, pause émetteur 0
  voie B : 11776 paquets de données reçus, 3915 vus pour la première fois (3.01 capture(s) par paquet distinct), 0 non classés ; affichés 3932 (de 3915 à 3932) ; perte par paquet émis 0.43 % (de 0.00 % à 0.43 %)
  voie H : 11752 paquets de données reçus, 7847 vus pour la première fois (1.50 capture(s) par paquet distinct), 0 non classés ; affichés 7847 (de 7847 à 7881) ; perte par paquet émis 0.00 % (de 0.00 % à 0.43 %)
```

```
[SIMULATION] perte par paquet émis (méthode journal, recalage simulation décalage -0.002 s ± 0.030 s) : 49 fenêtres packets lues, 47 retenues (47.0 s) ; exclues : terminé 0, pause récepteur 0, verrouillage inconnu 0, non verrouillé 0, hors journal 2, pause émetteur 0
  voie B : 22972 paquets de données reçus, 7931 vus pour la première fois (2.90 capture(s) par paquet distinct), 0 non classés ; affichés 7932 (de 7898 à 7965) ; perte par paquet émis 0.01 % (de -0.42 % à 0.43 %) - HORS DE [0, 1], voir la note
    note : voie B : borne du taux de perte hors de [0, 1] (central 0.0001, bornes -0.0042 à 0.0043) : l'encadrement contient une perte nulle ; valeurs brutes, non tronquées
  voie H : 4641 paquets de données reçus, 4098 vus pour la première fois (1.13 capture(s) par paquet distinct), 0 non classés ; affichés 15863 (de 15829 à 15896) ; perte par paquet émis 74.17 % (de 74.11 % à 74.22 %)
    corrélation : pertes groupées : surdispersion (indice corrigé 37.35 > 2.00 à l'échelle de 1 fenêtre(s), 45 blocs) ; un modèle à pertes indépendantes n'est pas plausible ; …
  voie V : … perte par paquet émis 93.75 % (de 93.73 % à 93.76 %)
  voie D : 22 paquets de données reçus, 22 vus pour la première fois … ; perte par paquet émis 99.86 % (de 99.86 % à 99.86 %)
```

```
[SIMULATION] perte par paquet émis (méthode journal, recalage simulation décalage -0.033 s ± 0.000 s) : 29 fenêtres packets lues, 28 retenues (27.7 s) ; …
  voie B : 9897 paquets de données reçus, 4475 vus pour la première fois (2.21 capture(s) par paquet distinct), 0 non classés ; affichés 4675 (de 4658 à 4692) ; perte par paquet émis 4.28 % (de 3.93 % à 4.62 %)
    corrélation : non concluant : indice corrigé 18.21, seuil 20.45 > 2 à l'échelle de 2 fenêtre(s) (13 blocs) : trop peu de blocs ou attribution aux bornes trop incertaine pour distinguer des pertes indépendantes de pertes groupées ; …
  voie H : 9872 paquets de données reçus, 7489 vus pour la première fois (1.32 capture(s) par paquet distinct), 0 non classés ; affichés 9349 (de 9332 à 9366) ; perte par paquet émis 19.90 % (de 19.75 % à 20.04 %)
    corrélation : pertes groupées : surdispersion (indice corrigé 5.97 > 4.06 à l'échelle de 2 fenêtre(s), 13 blocs) ; un modèle à pertes indépendantes n'est pas plausible ; …
```

Lecture **[SIMULATION]** :

- Canal idéal : aucune perte établie (bornes basses à 0) ; B vue 3,01 fois et les détails
  1,50 fois par paquet distinct, comme le prévoit la tenue (100 ms et 50 ms à 30 i/s).
- Canal `typical` sur capteur 960 × 540 : la perte par paquet émis de B est nulle à
  l'encadrement près (bornes −0,42 % à 0,43 %, signalées) alors que son taux d'échec par
  capture est 2,1 % : les recaptures (2,90 par paquet) rattrapent les échecs. Pour H, V, D, la
  perte par paquet émis (74 %, 94 %, 99,9 %) dépasse le taux d'échec par capture (59,2 %,
  89,2 %, 96,1 % dans la même sortie), faute de recaptures (≈ 1,1 capture par paquet reçu).
- 30 % d'images perdues : les états entiers disparaissent ensemble (18 paquets d'une même
  image), d'où la surdispersion par paquet sur H, V, D. Ordre de grandeur attendu pour un état
  vu par 1 ou 2 images avec la même fréquence : 0,5 × 0,3 + 0,5 × 0,09 = 19,5 %, pour 19,90 %
  [19,75 ; 20,04] mesuré en simulation ; pour B (3 images par état), 0,3³ = 2,7 % contre 4,28 %
  [3,93 ; 4,62] : l'écart n'est pas expliqué ici (images à cheval sur deux états ?). Ces calculs
  approchés ne servent pas de validation ; la validation est le §8.4.
- Pour l'étude `M4_etude_fragments.md` (seuil : pertes **indépendantes** ≥ 2–3 % par paquet
  émis) : l'outil sait mesurer la perte par paquet émis et ses bornes. **Corrigé après
  relecture (§9.1)** : il ne sait dire si elle est groupée que dans deux cas. Soit les pertes
  sont assez groupées pour dépasser le majorant de l'erreur d'attribution aux bornes (rafales
  d'environ une seconde, ou états entiers perdus par perte d'images). Soit la capture est assez
  longue pour que ce majorant devienne petit. Sur quelques minutes avec une caméra non
  synchronisée, le verdict est souvent « non concluant ». Dans le canal simulé, la perte
  d'images produit des pertes groupées par état, que le modèle indépendant de l'étude ne
  représente pas. Aucune donnée matérielle n'a été analysée ainsi : NOT RUN.

### 8.6 Non-régression sur l'essai 2 **[MESURE]**

La commande du §3, relancée avec le binaire de ce lot, produit une sortie texte **identique
ligne pour ligne** aux 45 lignes du §3 (comparaison automatique, 0 ligne différente) : ces
traces 0.1.0 n'ont pas de ligne `packets`, `perte_par_paquet_emis` y vaut `null`.

### 8.7 Vérifications

- `cargo fmt --all -- --check` : aucun écart.
- `cargo clippy -p vorqalux --all-targets -- -D warnings` : aucun avertissement.
- `cargo test -p vorqalux` : **62 réussis, 0 échec, 6 ignorés** (ignorés existants : volume,
  longues durées), unitaires 17 (+1 : `packets`), `analyze_frames` 3, `analyze_trace` 10
  (test (a) renforcé : lignes `packets`, Σ `data` = `packets_data`, perte par paquet émis du
  canal idéal), `cli_commands` 8, `manifest_refusal` 1, `packet_loss` 5 (nouveau), `t05_optical`
  3, `t06_no_network` 4, `t07_resume` 4, `t08_async` 1, `t14_adversarial` 5, `txlog_fixture` 1
  (nouveau). Aucun test existant supprimé ni affaibli.
- Fins de ligne (phrase corrigée au §9.7) : fins de ligne d'origine conservées, LF pour tous les
  fichiers sauf `apps/cli/README.md` et `apps/cli/src/rxdrive.rs`, en CRLF à HEAD comme après ;
  nouveaux fichiers en LF, fixture comprise ; `git diff --stat` et
  `git diff --stat --ignore-cr-at-eol` donnent les mêmes nombres.

### 8.8 Limites et NOT RUN

- **NOT RUN** : toute donnée matérielle ; trace Android à lignes `packets`, journal de
  `vorqalux-tx send` en plein écran, essai téléphone. La perte par paquet émis n'a été calculée
  que sur des chaînes simulées.
- Les bornes supposent que chaque état est vu, s'il l'est, avec un délai compris dans
  `[−u, d + u]` après son affichage : latence d'ingestion, pose et lecture doivent être incluses
  dans `--offset-uncertainty-s` ; avec un recalage UTC (1 s par défaut), les bornes s'élargissent
  d'environ 2 × (u + d) × débit par suite de fenêtres contiguës.
- Réémissions détectées seulement par un `first_data` identique sur la même voie : une
  réémission décalée d'un fragment échappe à la détection (`data_first_seen` sous-compte alors,
  la perte est surestimée).
- L'indicateur de corrélation est un indicateur simple, pas un test statistique exact. Il ne
  sépare pas les pertes groupées dans le temps des pertes groupées par état. Sa forme actuelle
  (indice et majorant d'attribution, sans part des blocs sans perte ni plus longue suite) est
  décrite au §9.1.
- Le §6 « Recaptures » ci-dessus (perte par paquet émis « hors contrat v1 ») est dépassé par ce
  lot pour les traces qui portent des lignes `packets`.

## 9. Corrections après relecture adverse (2026-12-02)

La relecture adverse du lot §8 a rendu sept défauts. Pour chacun, j'ai d'abord vérifié s'il
était fondé en le reproduisant. Quand il l'était, j'ai écrit un test qui échoue avant la
correction et passe après, puis j'ai corrigé. Aucun test existant n'a été affaibli : les cinq
tests de `tests/packet_loss.rs` gardent leurs assertions, et le générateur de chaîne paramétré
reproduit à l'identique leur suite aléatoire (configuration `BASE`, aléas des variantes tirés
d'un second générateur).

Nature des chiffres : **[TEST]** et **[SIMULATION]** seulement. Aucune donnée matérielle :
**NOT RUN**. Fichiers de travail : `D:/dev/VORQALUX/work/cloture/correctifs/`, qui contient une
copie du générateur indépendant du relecteur (`gen.py`, `cmp.py`, `disp.py`, `run.sh`, venus de
`../revue/`).

### 9.1 Défaut 1 (majeur, fondé) : faux « pertes groupées » sur des pertes indépendantes

**Reproduction.** Le générateur du relecteur, relancé avec le binaire d'avant correction
(`bash run.sh ind_$sd 7.6543 0.0 --seed $sd --p-emit 0.03 --seconds 300 --lat 0.02,0.02
--tick-jitter 0,0`, sd = 21 à 23), donne pour 21 : B 2,94, V 2,75 (« pertes groupées »). Sur la
même chaîne, `disp.py` donne l'indice de dispersion des pertes **vraies** par fenêtre : B 0,99,
H 1,04, V 1,03, D 0,90. L'écart entre affichés centraux et affichés vrais va de −16 à +16 par
fenêtre. Mon propre test reproduit le défaut une fois la présentation 0 placée à 7,6543 s,
valeur de la relecture. Les états de B commencent alors à x,x543 s ; leur première vue
(latence 20 ms, plus 0 à 33 ms) chevauche la borne des fenêtres, et la phase de la caméra
(29,97 i/s) décide du côté. Avant correction, au moins 10 verdicts « pertes groupées » sur les 12
du cas 0. Avec 3,0371 s (valeur des premiers tests), aucune borne n'est ambiguë : c'est ce qui
avait masqué le défaut.

**Cause.** L'ancien indicateur estimait la variance d'attribution par l'opposé de la covariance
de rang 1 des résidus. Or les erreurs d'attribution dérivent lentement : elles sont
autocorrélées positivement, et l'estimateur s'effondre.

**Correction** (`apps/cli/src/trace_analysis/packet_loss.rs`, `correlation`) :

- On n'estime plus la part d'attribution, on la **majore**. À chaque borne d'un bloc, l'erreur
  d'attribution tient dans un intervalle d'étendue `X` = paquets affichés dans l'intervalle des
  décalages `[−(u + d), +u]` autour de la borne (lus dans le journal). La variance de l'erreur
  d'un bloc est donc ≤ `(X_g + X_d)²/4` (inégalité de Popoviciu), quelles que soient sa loi, sa
  dérive ou son autocorrélation. D'où `attribution_max = Σ (X_g + X_d)²/4 / Σ n·p̂·(1 − p̂)`,
  écrit par échelle avec `indice_min = D − attribution_max`.
- Seuils : quantiles de χ²_k/k à ±3 écarts-types (Wilson–Hilferty, k = blocs) au lieu de
  `1 + 3·√(2/k)`. L'approximation normale était trop basse pour peu de blocs : à k = 33, 1,74
  au lieu de 1,90. Le quantile exact, calculé par la fonction gamma incomplète, vaut 62,75/33 =
  1,9015. Test unitaire `chi2_quantiles_match_tables`.
- Deux échelles, toutes deux fixées par la géométrie (jamais par l'indice observé) :
  `echelle_surdispersion` minimise `attribution_max + max(seuil_haut, 2)` ; `echelle_retenue`
  (compatibilité, sous-dispersion) est la plus grande dont le seuil haut est ≤ 2, soit 28 blocs
  ou plus.
- Verdict : « pertes groupées » seulement si `D − attribution_max > max(seuil_haut, 2)` ;
  « sous-dispersion » si `D < seuil_bas` (défaut 4) ; « compatible » si `D` est entre les
  seuils, avec mention explicite que la sous-dispersion n'est pas exclue quand
  `D − attribution_max < seuil_bas` ; sinon « indéterminé » ou « non concluant ».
- Champs retirés : `variance_bord`, `part_bord`, `indice_corrige`, `seuil`,
  `seuil_independance`, ainsi que les quatre indicateurs secondaires (défaut 3). Champs
  ajoutés : `attribution_max`, `indice_min`, `seuil_haut`, `seuil_bas` (par échelle et à
  l'échelle retenue), `echelle_surdispersion`. Contrat §6.4 et exemple §7.6 mis à jour.

**Test** `independent_loss_with_incommensurate_camera_is_never_flagged_grouped` **[TEST,
SIMULATION]** : 3 cas × 3 graines × 4 voies, 300 s, perte indépendante de 3 % par paquet émis.
Cas 0 : présentation 0 à 7,6543 s, 29,97 i/s, latence 20 ms, fenêtres d'une seconde,
u = 0,02 s. Cas 1 : même chose avec une latence uniforme de 10 à 90 ms, des fenêtres de
1 s + U(−0,02 ; +0,08) et u = 0,1 s. Cas 2 : présentation 0 à 3,0371 s, 29,97 i/s. Exigences :
vérité dans les bornes pour les 36 voies, aucun « pertes groupées », aucune « sous-dispersion »,
aucun indicateur secondaire écrit. Sortie de `cargo test -p vorqalux --test packet_loss --
--nocapture --test-threads 1` :

| Cas | Verdicts (12 voies) | Vérité dans [min, max] |
|---|---|---|
| 0 (7,6543 s, latence fixe) | 3 compatibles, 9 non concluants (indices bruts 1,96 à 4,14) | 12 / 12 |
| 1 (latence 10–90 ms, fenêtres irrégulières) | 12 non concluants (indices 2,56 à 5,04 ; majorant d'attribution 60 à 90) | 12 / 12 |
| 2 (3,0371 s) | 12 compatibles | 12 / 12 |

Les tests existants passent sans changement d'assertion :

| Cas | Voie | Vérité | Analyse [min ; max] | Verdict après correction |
|---|---|---|---|---|
| indépendantes 3 %, 100 s, 30 i/s | B | 0,02939 | 0,02828 [0,01937 ; 0,03710] | compatible (indice 0,99 ≤ 1,82, échelle 2, 39 blocs ; sous-dispersion non exclue) |
| | H, V, D | 0,02943 ; 0,03111 ; 0,03057 | inchangées | compatible (0,75 ; 1,22 ; 0,82 ≤ 1,82) |
| rafales, 200 s | B | 0,03314 | 0,03262 [0,02849 ; 0,03675] | groupées (indice 39,81, attribution ≤ 13,57, au moins 26,24 > 2,89, échelle 16, 10 blocs) |
| | H, V, D | 0,03234 ; 0,03261 ; 0,03401 | inchangées | groupées (au moins 59,89 ; 50,08 ; 65,58 > 2,89) |

**Générateur indépendant du relecteur, relancé avec le binaire corrigé [SIMULATION]**
(`correctifs/ind.txt`, `correctifs/autres.txt`) :

- `ind_21` à `ind_26` (29,97 i/s, mêmes commandes que la relecture) : 0 « pertes groupées »,
  13 compatibles, 11 non concluants. Avant : 5 selon la relecture, et les 5 se retrouvent en
  relançant les graines 21 à 23 avec l'ancien binaire.
- `ind30_21` à `ind30_23` (30 i/s) : 11 compatibles, 1 non concluant. C'est B d'`ind30_23`,
  avec un indice de 1,92 contre un seuil haut de 1,90 : un dépassement de cette taille reste
  admissible au niveau de 3 écarts-types.
- `bash run.sh b1_burst 7.6843 0.07 --seed 5 --p-emit 0.005 --burst 0.25,0.04,0.25,0.2
  --seconds 300` : 4 voies « pertes groupées » (au moins 10,77 ; 29,46 ; 29,35 ; 27,67).
- `bash run.sh ind_var 7.6843 0.07 --seed 8 --p-emit 0.03 --seconds 300` (latence 10–90 ms,
  fenêtres irrégulières, pauses, décrochage) : 4 non concluants.
- Vérité dans les bornes : 60 voies sur 60 (36 dans `ind.txt`, 24 dans `autres.txt`).

**Limite qui demeure.** Avec u de quelques dizaines de millisecondes et une caméra non
synchronisée, quelques minutes de capture donnent le plus souvent « non concluant ». Le
majorant d'attribution décroît comme 1/M (M fenêtres par bloc) : seule une capture plus longue
le rend petit devant le seuil. Je n'ai pas mesuré la durée nécessaire. Des pertes fortement
groupées (rafales d'environ une seconde, états entiers perdus) sont, elles, détectées dès
200 s.

### 9.2 Défaut 2 (majeur, fondé) : bornes fausses quand le journal a perdu des lignes

**Reproduction.** `bash run.sh j2_drop 7.6843 0.07 --seed 42 --p-emit 0.03 --seconds 200
--drop-lines 0.01` (257 lignes `present` perdues), binaire d'avant : B 0,02991 hors de
[0,01367 ; 0,02421], de même pour H, V et D, avec `hors_domaine = false` et aucune note.

**Correction.**

- `read_txlog` compte `presentations_manquantes` (numéros absents entre le plus petit et le plus
  grand lus).
- `journal_gap` (`trace_analysis.rs`) construit un `JournalGap` : il y a perte de lignes si
  `journal_dropped > 0`, si des numéros manquent, ou s'il y a un déficit sans troncature. Le
  déficit par voie est `packets_data` de la ligne `end` − Σ `data` lus.
- Avec perte de lignes, `lane_result` ajoute le déficit à `emis_max`. Sans ligne `end`, il met
  `emis_max` et `taux_perte_max` à `null`.
- La valeur centrale est corrigée au prorata du déficit (lignes perdues supposées réparties
  uniformément) ; les `emis` par fenêtre ne le sont pas.
- Chaque voie porte une note « journal incomplet », et le verdict de corrélation devient « non
  concluant : journal incomplet ».
- Une troncature seule (`journal_truncated`) ne change rien : les fenêtres au-delà sont déjà
  écartées.

**Test** `dropped_journal_lines_widen_the_upper_bound` **[TEST, SIMULATION]**, 1 % de lignes
perdues sur 200 s. Avant correction : B 0,02879 hors de [0,01781 ; 0,02622]. Après :

| Voie | Vérité | Analyse [min ; max] | Élargissement |
|---|---|---|---|
| B | 0,02879 | 0,02846 [0,01781 ; 0,03294] | +220 paquets |
| H | 0,02957 | 0,02958 [0,01675 ; 0,03294] | +659 |
| V | 0,03017 | 0,03018 [0,01736 ; 0,03353] | +659 |
| D | 0,02875 | 0,02876 [0,01592 ; 0,03212] | +659 |

Sans la ligne `end`, le test vérifie que `taux_perte_max` vaut `null` et que la note est
présente. `j2_drop` relancé : B 0,02991 dans [0,01367 ; 0,03605], centrale 0,03042 ; H, V et D
dans leurs bornes.

### 9.3 Défaut 3 (mineur, fondé) : indicateurs secondaires dégénérés

Reproduit dans la sortie d'avant : l'exemple §7.6 affichait `plus_longue_suite_attendue` à 0,0
et `blocs_sans_perte_attendus` à 4,2e-07. À une erreur d'attribution de ± un état (16 paquets)
par borne, pour quelques pertes attendues par fenêtre, le signe de `L` d'un bloc n'est pas
mesurable. Ces quatre champs ne sont donc plus écrits, ni en JSON ni en texte (contrat §6.4,
avec la raison). Le test du §9.1 exige leur absence ; avant correction, il échouait sur ce
point aussi.

### 9.4 Défaut 4 (mineur, fondé) : sous-dispersion déclarée « compatible »

**Reproduction.** `b3_periodic` (`--periodic 33 --fps 30`), binaire d'avant : 4 voies
« compatible », indice corrigé 0,05.

**Correction.** Verdict « sous-dispersion » si `D` < seuil bas (§9.1). Test
`periodic_loss_is_flagged_as_underdispersed` (un paquet émis sur 33 par voie, 300 s, 30 i/s) :
avant correction, B « compatible … indice corrigé 0,02 » ; après, 4 voies « sous-dispersion »
(indice 0,00 à 0,01 < seuil bas 0,42, échelle 8, 34 blocs), vérité dans les bornes.
`b3_periodic` relancé : 4 « sous-dispersion ».

**Limite.** À 29,97 i/s, l'attribution aux bornes ajoute de la variance et masque la
sous-dispersion. `b3p2997` (même commande sans `--fps 30`) donne 3 « compatible … une
sous-dispersion n'est pas exclue » et 1 non concluant. Le verdict le dit explicitement ; il
n'affirme pas l'indépendance.

### 9.5 Défaut 5 (mineur, fondé) : repli stationnaire avec pauses de l'émetteur

**Correction.** La valeur centrale prend `packets_data / duration_s`, pauses comprises et
supposées réparties uniformément, au lieu du débit actif × durée des fenêtres, qui revenait à
supposer qu'aucune pause n'y tombait. La note de la voie donne l'étendue selon la position des
pauses. Le texte de l'avertissement, qui affirmait déjà « les étale sur toute l'émission » sans
que le code le fasse, est maintenant exact.

**Test** `stationary_fallback_spreads_emitter_pauses` (pause de 2 s, 100 s) : avant, B 0,0494
pour une vérité de 0,0296 ; après, B 0,03000 (vérité 0,02960), H 0,03091 (0,02940), V 0,03266
(0,03116), D 0,03218 (0,03067). Étendue de B selon la position des pauses : [0,0285 ; 0,0494].

**Chaîne du relecteur.** `python -I gen.py --out s2 --seed 12 --p-emit 0.03 --seconds 200`
(pause de l'émetteur de 3 s), bilan tiré de la ligne `end`, puis `vorqalux analyze-trace
s2_rx.jsonl --tx s2_tx.json --offset-s 7.6843 --offset-uncertainty-s 0.07` : B 3,12 % pour une
vérité de 0,03055 ; l'ancien calcul (cas « aucune » de la note) donnait 4,58 %.

### 9.6 Chaîne `vorqalux sim` du §8.5 réanalysée [SIMULATION]

Mêmes fichiers d'entrée, mêmes commandes que le §8.5 (l'analyse seule a été relancée).

- Les sorties texte sont identiques **hors lignes « corrélation »** (comparaison automatique).
- Nouvelles lignes de corrélation, 30 % d'images perdues : B « pertes groupées : surdispersion
  (indice 33.74, dont au plus 19.70 dû à l'attribution …, soit au moins 14.04 > 2.60 à l'échelle
  de 2 fenêtre(s), 13 blocs) ». Avant, B était « non concluant ». H, V, D : indice 7.57, dont
  au plus 2.64, soit au moins 4.93 > 2.60 : « pertes groupées ».
- Canal `typical` : H et V « pertes groupées » (au moins 110.97 et 33.19 > 2.78), D
  « compatible … sous-dispersion non exclue ».
- Canal idéal : « aucune perte établie ».

L'exemple JSON du contrat §7.6 reprend cette sortie.

### 9.7 Défaut 6 (mineur, fondé en partie) : fins de ligne

La preuve du relecteur ne tient pas. `grep -c $'\r$'` sous Git Bash compte toutes les lignes
d'un fichier passé en argument, même sans aucun CR : il rend 735 pour
`apps/cli/tests/packet_loss.rs`, qui ne contient aucun octet CR. Comptage aux octets (Python,
`count(b'\r\n')`) :

- aucun CR dans `trace_analysis.rs`, `trace_analysis/packet_loss.rs`, `tests/packet_loss.rs`,
  `TRACE_FUNNEL.md`, ce rapport ni la fixture ;
- `apps/cli/README.md` et `apps/cli/src/rxdrive.rs` sont entièrement en CRLF, à HEAD comme dans
  l'arbre (README : 142/142 à HEAD, 174/174 après ce lot).

La phrase du §8.7 était pourtant fausse pour ces deux fichiers : elle est corrigée.
`README.md` a été modifié par un script qui écrit des CRLF ; les autres, par l'outil Edit en LF.

### 9.8 Défaut 7 (mineur, fondé) : invariant `Σ data = packets_data`

Vérifié dans `crates/ffi/src/session/rxcore.rs` (lecture seule) : `self.caller.record` compte
tout paquet ingéré (l. 158), alors que `packet_window` est créé dans `start_trace` (l. 523-526)
seulement si `trace_packets` est actif, et remis à `None` dans `stop_trace` (l. 550).
Contrat §6.1.2 corrigé : `Σ data` sur une trace = `packets_data(fin) − packets_data(début de
trace)` ; l'égalité simple ne vaut que pour une trace démarrée avant toute ingestion (cas de
`vorqalux sim`, seul vérifié par test).

### 9.9 Vérifications finales

- `cargo fmt --all -- --check` : aucun écart.
- `cargo clippy -p vorqalux --all-targets -- -D warnings` : aucun avertissement.
- `cargo test -p vorqalux` : **67 réussis, 0 échec, 6 ignorés**. C'est 62 + 5 : unitaires 18
  (+1 `chi2_quantiles_match_tables`) et `packet_loss` 9 (+4 : défauts 1 et 3, 4, 2, 5). Aucun
  test existant supprimé ni affaibli.
- `apps/cli/README.md` : description de l'indicateur, du journal incomplet et du repli mise à
  jour (aucune option ne change).
- **NOT RUN** : toute donnée matérielle (trace Android à lignes `packets`, journal de
  `vorqalux-tx send`, essai téléphone).
