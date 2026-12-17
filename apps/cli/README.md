# `vorqalux-lab` : outil de recherche en ligne de commande VORQALUX

Outils en ligne de commande du profil P0 (DOSSIER §9, RECHERCHE_V2 §7). Aucune sous-commande
n'ouvre de socket ni n'accède au réseau. `sim` et `logical` produisent des résultats de
**simulation** : ils ne sont jamais présentés comme des mesures matérielles.

Compilation (Git Bash, depuis la racine du dépôt) :

```
source tools/env.sh
cargo build --release -p vorqalux-lab      # binaire : <target>/release/vorqalux-lab.exe
```

## Sous-commandes

| Commande | Rôle |
|---|---|
| `inspect FILE [--refresh 60] [--json]` | taille, SHA-256, C, d, K, R, F, manifest_id, tag, durées THÉORIQUES d'un cycle par voie |
| `export-frames FILE --out DIR --count N [--scale 4] [--lanes bhvd] [--refresh 60] [--force]` | PNG (gris sRGB 8 bits) de N présentations réelles, `frames.json` de métadonnées |
| `decode-frames DIR --store DIR [--fps F] [--trace t.jsonl]` | rejeu d'un dossier d'images → Demodulator → Receiver, finalisation si complet ; PNG d'`export-frames` ou enregistrement PGM + `frames.jsonl` du récepteur Android |
| `analyze-frames DIR [--fps F] [--json]` | diagnostic image par image (détection, marqueurs, macro-cellule, résidu d'homographie, paquets valides et échecs RS par voie et par tuile, étalons, netteté) puis résumé ; mêmes formats que `decode-frames` |
| `sim FILE --store DIR [--preset ideal\|typical\|harsh] [--params p.json] [--camera-fps 30] [--resolution 1920x1080] [--screen 1920x1080] [--lanes bhvd] [--loss p] [--blur σ] [--seed s] [--max-seconds 600] [--trace t.jsonl] [--tx-report tx.json] [--tx-log tx.jsonl]` | boucle optique synthétique complète (vq-sim) ; bilan `emission` et journal `present` de l'émetteur simulé |
| `logical FILE --store DIR [--loss p] [--burst L] [--lanes b] [--start-offset N] [--seed s] [--kill-at pct] [--max-slots N] [--max-file-size octets] [--p0-rates] [--measure-rss] [--trace t.jsonl]` | transport logique sans optique |
| `bench [--prepare-mib 64] [--reps 10] [--out bench.json]` | micro-mesures locales, sortie JSON |
| `analyze-trace RX.jsonl [RX2.jsonl …] [--tx bilan.json] [--txlog tx.jsonl] [--window 10] [--offset-s S] [--offset-uncertainty-s U] [--rx-offset-s S …] [--stall-min-s 5] [--loss-threshold 0.1] [--json] [--csv f.csv]` | entonnoir de débits (docs/TRACE_FUNNEL.md) d'une ou plusieurs traces du récepteur, rapproché de l'émetteur |

Toutes les commandes de transfert acceptent `--json` (rapport sur la sortie standard, lignes de
progression sur la sortie d'erreur). Codes de sortie : 0 succès, 1 erreur, 2 transfert
incomplet (budget épuisé), 3 fichier final différent de la source, 4 réception bloquée
(statut `REFUSED` : manifeste refusé par le récepteur, par exemple taille au-delà de
`--max-file-size`, 100 Gio par défaut ; statut `SUSPENDED` : session suspendue), 64 arguments
invalides. Un run bloqué s'arrête de lui-même, motif dans `blocked_reason` et dans l'événement
`fail` de la trace.

`--burst L` exige `--loss` ≤ L/(L+1) : chaque rafale est suivie d'au moins un paquet reçu.
Les débits rapportés (`logical_bytes_per_s`, `simulated_verified_bytes_per_s`) ne comptent que
les octets vérifiés par le run lui-même (hors chunks conservés d'une reprise) et valent `null`
quand rien n'a été mesuré (aucun paquet émis, aucune durée simulée) ; de même, la taille d'un
rejeu sans manifeste confirmé est `null`, jamais 0.

Le magasin `--store` est celui du récepteur persistant (`sessions/<manifest_id>/…`) : relancer
la même commande sur le même magasin reprend la session (chunks vérifiés conservés). Lancer une
commande avec `--store` vaut accord pour y écrire ; `sim` et `logical` ne confirment que le
manifeste de leur propre émetteur, `decode-frames` le premier manifeste valide vu.

## Exemples

```
vorqalux-lab inspect photo.jpg
vorqalux-lab export-frames photo.jpg --out frames --count 600 --scale 2
vorqalux-lab decode-frames frames --store rx
vorqalux-lab analyze-frames D:/dev/VORQALUX/work/frames/20261202-180235   # images rapatriées par tools/pull-frames.sh
vorqalux-lab sim photo.jpg --store rx-sim --preset typical --lanes b --trace sim.jsonl
vorqalux-lab logical gros.bin --store rx-log --loss 0.1 --kill-at 60   # arrêt brutal à 60 %
vorqalux-lab logical gros.bin --store rx-log --loss 0.1                # reprise
vorqalux-lab bench --out bench.json
vorqalux-lab sim photo.jpg --store rx-sim --trace rx.jsonl --tx-report tx.json --tx-log tx.jsonl
vorqalux-lab analyze-trace rx.jsonl --tx tx.json --txlog tx.jsonl --csv debits.csv
vorqalux-lab analyze-trace avant.jsonl apres.jsonl --tx essai_tx.json --rx-offset-s 0 --rx-offset-s 101.4
```

## `analyze-trace` : entonnoir de débits

Lit une ou plusieurs traces JSONL du récepteur (Android ou CLI), dans l'ordre chronologique
(reprise après arrêt : une trace par exécution du récepteur), et sort les débits du contrat
docs/TRACE_FUNNEL.md §4 : `brut_affiche` (émetteur), `brut_recu_correct`, `corrige`,
`nouveaux`, `doublons`, `inutiles`, symboles nouveaux / doublons / inutiles par seconde,
`utile_final`, en octet/s et en Kio/s, avec le rendement de chaque étage, au global, par
fenêtre (`--window`, 10 s par défaut) et par intervalle entre relevés (`series`, en JSON).
Rapport détaillé et limites : `research/reports/M4_instrumentation_analyse.md`.

- **Bases de calcul.** Lignes à objet `funnel` : formules du contrat (mêmes valeurs que
  `Funnel::rates_since`). Traces 0.1.0 sans `funnel` : repli sur `packets_valid`,
  `rs_failures`, `unique_symbols`, `duplicate_symbols`, `verified_bytes` (et
  `optical_verified_bytes` du récepteur Android) ; les étages absents (fragments, verrouillage,
  décodage) valent `null`, jamais 0.
- **Horloges.** Chaque trace a sa propre horloge : `monotonic_ns`, ou `sim_time_ns` quand tous
  les relevés le portent (temps simulé de `sim`, horodatage des images de `decode-frames`).
  Placement des traces sur un axe commun : `--rx-offset-s` (une valeur par trace), sinon UTC des
  deux traces, sinon enchaînement sans écart (écart réel inconnu, signalé). Émetteur : recalage
  `--offset-s` (instant de sa présentation 0 sur l'axe du récepteur, incertitude
  `--offset-uncertainty-s`), sinon UTC des deux côtés (incertitude déclarée, 1 s par défaut),
  sinon exact en simulation (`rx_clock_offset_s` du bilan de `sim` ; incertitude 0, ou
  `--offset-uncertainty-s` s'il est donné : temps de pose et de lecture de la caméra simulée
  pour la perte par paquet émis). Les deux appareils n'ont aucune horloge commune : le recalage
  et son incertitude sont toujours écrits.
- **Perte par paquet émis** (`perte_par_paquet_emis`, contrat §6.4). Avec des lignes `packets`
  dans la trace (récepteur Android ; `sim --trace --progress N`) : par voie et par fenêtre,
  paquets de données reçus, distincts, vus pour la première fois (`data_first_seen`),
  recaptures. Avec `--txlog` recalé : paquets de données affichés par voie sur les mêmes
  fenêtres (champ `data` de chaque état du journal, borné par `t_ns`), taux de perte central et
  bornes (incertitude du recalage `u` et durée d'un état `d` : décalages dans [−(u + d), +u],
  encadrement aux bords de chaque suite de fenêtres contiguës), seulement sur les fenêtres
  verrouillées (≥ 90 % des images), hors pause des deux côtés et avant la fin du transfert ;
  indicateur de corrélation des pertes (indice de dispersion par blocs de fenêtres, comparé
  aux quantiles du χ² ; « pertes groupées » seulement au-delà d'un majorant de la part due à
  l'attribution des états aux bornes) et verdict (« compatible avec des pertes
  indépendantes », « pertes groupées », « sous-dispersion », indéterminé ou non concluant).
  Journal à lignes `present` perdues : borne haute élargie du déficit de la voie (ligne `end`),
  ou `null`. Sans journal mais avec un bilan `emission` recalé : repli global étiqueté
  `bilan_stationnaire` (sans bornes, pauses de l'émetteur réparties uniformément) ; sinon
  `null`. Un taux ou une borne hors de [0, 1] est écrit brut et signalé
  (`hors_domaine`). Déclarer dans `--offset-uncertainty-s` la latence d'ingestion du récepteur
  en plus de l'écart des horloges.
- **Débit utile et reprise.** `utile_final` global et par fenêtre : somme des intervalles entre
  relevés consécutifs (une reprise au milieu d'une trace n'annule que son propre intervalle) ;
  l'intervalle d'une reprise sans session antérieure (trace Android démarrée avant le
  manifeste) vaut `bytes_verified_optical` de la session reprise.
- **Détections.** Périodes sans symbole nouveau alors que des paquets valides arrivent, avec le
  taux d'échec RS de la période : sous `--loss-threshold`, rediffusion de données déjà reçues
  (queue d'ordonnancement) **probable** ; au-dessus ou inconnu, des fragments nouveaux affichés
  puis perdus ne peuvent pas être exclus : seul le journal de l'émetteur peut trancher.
  Périodes de pertes par voie (taux d'échec RS + CRC
  par capture ≥ `--loss-threshold`), changements de régime de pertes, attente entre
  l'avant-dernier et le dernier chunk, temps au premier accrochage, part du temps accroché /
  sans écran / sans image / en pause / terminé ; avec les lignes `tiles` : pertes par tuile et
  par rangée ; avec le bilan : captures valides par paquet affiché (recaptures comprises, ce
  n'est pas un taux de réception par paquet émis ; captures et durée prises sur les mêmes
  intervalles, hors pause et hors fin de transfert) ; avec `--txlog` : rafraîchissements manqués
  de l'émetteur rapprochés des changements de régime (corrélation temporelle simple).
- **Entrées hostiles.** Lignes de plus de 1 Mio, JSON invalide, types inattendus, relevés qui
  reculent : comptés (`entrees[]`) et ignorés ; tailles et nombres de relevés bornés ; temps de
  calcul quasi linéaire jusqu'aux bornes (200 000 relevés, 1 000 000 de points par voie,
  100 000 événements, 200 000 fenêtres `packets`, 4 000 000 d'états du journal) ; lignes
  `packets` sans bornes, voies incohérentes, fenêtres qui reculent ou se recouvrent : comptées
  (`lignes_paquets_invalides`, `voies_paquets_incoherentes`, `fenetres_paquets_desordonnees`) ;
  aucune panique. Code 1 si aucune trace n'a deux relevés datés, 64 pour un bilan émetteur illisible
  ou une option hors domaine.
- **Bilan émetteur.** Objet `emission` du contrat (§6.2), ou bilan historique de
  `vorqalux-tx` 0.1.0 (`stats.lanes[].packets`, `elapsed_s` ; géométrie P0 supposée).
- **Journal émetteur** (`--txlog`). Lu tel que l'application `vorqalux` (binaire `vorqalux-tx`
  avant IND-I2-13) l'écrit (`interval_ns` absent de la première ligne `present`, `logical`, `underflow`, `state_index`, champs par état
  `manifest`, `data`, `idle`, `source`, `repair`, `symbols_*`, `first_data`, `last_data`,
  `work_ns`) ; fixture réelle `tests/fixtures/txlog_simulate/`. Un journal sans `data` par
  état (format antérieur) reste lisible, sans perte par paquet émis.

## Notes

- `--kill-at` appelle `std::process::abort()` : aucune fermeture propre (test de reprise T07).
- `--measure-rss` lit le pic de mémoire résidente en fin de run : `VmHWM` sous Linux, compteur
  `PeakWorkingSet64` du processus via PowerShell sous Windows (`unsafe` est interdit dans le
  workspace, l'appel direct à `GetProcessMemoryInfo` n'est donc pas utilisé).
- `decode-frames` dérive les horodatages d'une cadence déclarée (`--fps` ou `frames.json`) :
  ce n'est pas une mesure. Pour un enregistrement PGM du récepteur, l'horodatage capteur de
  `frames.jsonl` est utilisé quand il est présent (champ `frames_sensor_timestamp` du rapport).
- Format d'un enregistrement (`crates/ffi/src/session/framedump.rs`) : `frame_NNNNNN.pgm` (P5,
  8 bits, plan Y sans remplissage) et `frames.jsonl` (une ligne par image : `file`,
  `frame_seq`, `sensor_timestamp_ns`, `exposure_ns`, `iso`, `rotation_deg`, résultat `demod` du
  téléphone). Sans `frames.jsonl`, les `*.pgm` du dossier sont lus dans l'ordre des noms. Les
  noms de l'index doivent être des noms simples `*.pgm` (aucun chemin) ; les lignes refusées
  sont listées dans `index_problems`.
- `analyze-frames` analyse chaque image seule (suivi réinitialisé) et recopie à côté le
  résultat du téléphone (`phone`) ; état d'une voie dans une tuile : `ok`, `rs_fail` (SNR ≥
  seuil, RS + CRC en échec), `low_snr` (sous le seuil), `inactive` ; texte : `o`, `x`, `s`,
  `.`. Netteté : largeur de front 10–90 % aux bords des étalons, en lumière linéaire (0,8 px
  pour un front parfait, ≈ 2,563·√(σ² + 1/6) px pour un flou gaussien σ). `ring_quality` dit
  si l'anneau des tuiles est lisible, ce n'est pas une mesure de netteté.
- Traces JSONL : champs minimaux de BENCHMARK.md, `source = "simulation"`, champs non mesurés à
  `null` (`thermal_status`, `cpu_time_ns`, `utc`, et `git_commit` hors variable
  `VORQALUX_GIT_COMMIT` à la compilation). Champ `funnel` (docs/TRACE_FUNNEL.md §6.1) dans les
  lignes `progress` sans voie et `complete` / `fail`, `null` ailleurs : étage PHY rempli par
  `sim` et `decode-frames`, `null` en `logical` ; relevé initial (`progress` à l'instant 0)
  avant la première capture ou le premier paquet. Lignes `tiles` (cumuls par tuile, même forme
  que la trace Android) après chaque ligne `progress` sans voie de `sim` et `decode-frames`.
  `sim_time_ns` porte le temps simulé (`sim`) ou l'horodatage des images depuis la première
  (`decode-frames`). Dans `sim`, `packets_valid` des lignes `progress` **par voie** reste un
  incrément depuis la ligne précédente (cumul dans la trace Android) ; `analyze-trace` en tient
  compte (`mode = "optical-sim"`), premier point compris. Des lignes par voie à 0 accompagnent
  le relevé initial et des lignes finales précèdent `complete` / `fail` : Σ voies =
  `phy_packets_valid`. Avec `--trace` et `--progress N > 0`, `sim` écrit aussi une ligne
  `packets` (même forme que la trace Android, docs/TRACE_FUNNEL.md §6.1.2) après chaque ligne
  `tiles` et une dernière pour la fenêtre entamée : bornes en ns de temps simulé, Σ `data` =
  `packets_data` de l'entonnoir. Le journal `--tx-log` de `sim` a la forme de celui de
  `vorqalux` (lignes `present` aux mêmes clés).
