# Pièces de la séance B (FF1, 2026-12-04)

Rapport : `docs/reports/FF1_seanceB.md`. Procédure suivie : `docs/reports/FF1_seanceB_procedure.md`.

Origine : dossier de séance hors dépôt `D:/dev/VORQALUX/work/lab/seanceB-20261204/` (lecture
seule). Chaque pièce a été copiée **octet pour octet** (SHA-256 dans `SHA256SUMS` ; voir toutefois la note du 2026-12-07 en fin de fichier), après une
recherche de motifs sensibles (numéro de série, « adb -s », adresse IPv4, « Users », nom de
compte, « ssh », clé) qui n'a rien trouvé dans les pièces retenues. Aucune pièce ne dépasse
5 Mo (la plus grosse, `F-r3/diag/state_codes.csv`, fait 0,86 Mo ; 11 Mo au total). Aucune image,
aucun brut (`luma.raw`, 7,2 Gio par rafale) n'est copié.

## Statuts

- **MESURE** : transfert physique (écran PC filmé par le téléphone) décodé HORS LIGNE sur le PC
  par `vorqalux fast-decode` ; seule la SHA-256 relue établit un transfert. Le champ `nature` de
  `summary.txt` (« REJEU hors ligne d'un jeu de capture ») désigne le décodage hors ligne d'un jeu
  réellement filmé : ce n'est pas un rejeu en coset.
- **REJEU** : diagnostic en coset référencé (`ff1-labreplay ff1-run`) sur les mêmes images
  filmées : mesure du canal et « qu'aurait donné chaque code » ; pas un transfert.
- **CALCUL** : débits NET de `docs/reports/data/ff1_hauts_rendements/net_rates.py` (règle D5 de
  l'ADR 0012) et tableaux dérivés de `tableau.py`.
- **CONTRÔLE** : relevés du banc (capture, émetteur, cadrage, rapatriement, copie).

## Par rafale (`F-r1` à `F-r4`)

| Pièce | Origine | Statut |
|---|---|---|
| `decode.out` | sortie de `vorqalux fast-decode` (progression et résumé) | MESURE |
| `decode/rapport/summary.txt`, `summary.json` | résumé du décodage : images, états, blocs, débit UTILE de fichier, SHA-256, coûts de calcul | MESURE (coûts : TEST sur ce PC) |
| `decode/rapport/codes.csv` | pertes de blocs du code affiché | MESURE |
| `decode/rapport/etats.csv`, `images.csv`, `progression.csv` | par état, par image, chunks vérifiés en fonction du temps capteur | MESURE |
| `diag.out`, `diag/summary.txt`, `diag/verdict.json` | diagnostic référencé (`ff1-labreplay ff1-run`) : cohérence de la référence, erreur dure, information mutuelle, carte par zones, rejeu des douze codes | REJEU |
| `diag/net.csv` | débits NET par code (ε = 10 %, 6,8 %, 5 %, ε_D5, borne basse) ; recalculé à l'identique depuis ces pièces (§10 du rapport) | CALCUL sur REJEU |
| `diag/zones.csv`, `zones_etats.csv` | erreur dure par zone 8 × 5 (totale, par état) | REJEU |
| `diag/blocks.csv`, `ff1_blocks.csv`, `state_codes.csv`, `states.csv`, `state_obs.csv`, `observations.csv`, `frames.csv`, `gmi.csv`, `reference.csv`, `produit_rejeu.csv`, `analyse/conditions.csv` | tableaux détaillés du diagnostic (entrées de `net_rates.py` : `state_codes.csv`, `analyse/conditions.csv`) | REJEU |
| `tx_bilan.json` | bilan de l'émetteur `vorqalux-tx` (présentations, états prolongés, temps de préparation, GPU) | CONTRÔLE |
| `tx_log.jsonl` | journal de l'émetteur (`vorqalux-ff1-txlog-1`, une ligne par état) ; entrée du diagnostic | CONTRÔLE |
| `tx_check.json` | couverture de la rafale par l'émetteur (avance, marge de fin, états prolongés pendant la rafale) | CONTRÔLE |
| `check.txt`, `check.json` | contrôle de la capture par `check_run.py` (images, pose, mise au point, rapatriement, HDR) | CONTRÔLE |
| `capture/meta.json`, `capture/stats.json` | métadonnées du jeu filmé (réglages demandés et appliqués, horodatages, thermique) | CONTRÔLE |
| `offload_manuel.json` | copie du brut vers la machine de calcul, SHA-256 vérifiés (destination sans adresse) | CONTRÔLE |
| `brut_local_supprime.txt` (F-r2, F-r4), `offload.out` (F-r4) | trace de la suppression du brut local après copie vérifiée | CONTRÔLE |

## Pièces communes

| Pièce | Origine | Statut |
|---|---|---|
| `cadrages/<HHMMSS>/cadrage.json`, `check.txt` | les sept contrôles de cadrage (`lab-run.sh --cadrage`, capture 1920 × 1080, 32 images) | CONTRÔLE |
| `cadrages.csv` | tableau construit par `tableau.py` à partir des `cadrage.json` : heure, échelle (pixels capteur par pixel d'écran, ramenée à 3840 × 2160), verdict de l'outil, images verrouillées, marqueurs vus (haut-gauche / haut-droit / bas-droit / bas-gauche), distance supposée, consigne | CONTRÔLE |
| `rafales.csv` | tableau des quatre rafales construit par `tableau.py` (colonnes `*_rejeu` : REJEU ; débits en Mio/s : CALCUL ; le reste : MESURE ou CONTRÔLE) | mixte, étiqueté |
| `chronologie.csv` | événements horodatés : contrôles de cadrage, envoi de la capture, rapatriement, suppression sur le téléphone, copie vers la machine de calcul. Les événements de rafale sont un **extrait expurgé** de `finish.json` (non copié : il porte le numéro de série ; le détail du rapatriement est réduit à octets, durée, débit et vérifications) | CONTRÔLE |
| `tableau.py` | recalcul de `cadrages.csv`, `rafales.csv` et des chiffres dérivés du rapport (bibliothèque standard) ; réécrit ces deux CSV dans ce dossier (à l'identique) | CALCUL |
| `session_verrouillee/controle_T8.json`, `controle_T8_deverr.json`, `controle_T8_deverr.out` | contrôle hors écran cadencé de l'émetteur, 400 états au code 3, même binaire et même commande : session verrouillée (préparation p50 29,5 ms) puis session ouverte (5,0 ms) ; état de la session relevé dans `STATUS.md`, non dans ces fichiers. Origine : `D:/dev/VORQALUX/work/ff1/seanceB/` | TEST (machine chargée) |
| `session_verrouillee/pleine_T8.out`, `pleine_T8/decode.json` | essai croisé pleine résolution session ouverte (`tools/ff1_croise.sh --mode pleine`, 120 images synthétiques) : front de `fast-decode` 48,8 ms par image (`timing.front_ms.mean`) | SIMULATION + TEST (machine chargée) |
| `SHA256SUMS` | empreintes de toutes les pièces de ce dossier (sauf lui-même) | - |

## Pièces écartées

- `run.json`, `finish.json`, `capture/*/pull.json`, `commands.log`, `session.env` : portent le
  numéro de série du téléphone ; `clock.json`, `status_end.json`, `displays.json`,
  `phone_frames.jsonl`, `vorqalux-tx.out` : écartés par principe (certains portent le numéro de
  série). Les informations utiles qu'ils contiennent sont reprises sans lui : variante du plan et
  écart de F-r4 (`run.json` → `ff1.plan`, `ff1.override`), SHA-256 de l'émetteur (identique à
  celui du binaire figé, rapport §2), chronologie (`chronologie.csv`).
- `luma.raw` (7,2 Gio par rafale), `capture/*/frames.jsonl` (métadonnées par image du brut) :
  bruts, non copiés ; ils restent sur la machine de calcul (F-r1, F-r2, F-r4) et en local (F-r3).
- `decode/store/` : fichier reconstruit (24 ou 30 Mio, identique au fichier émis) et journal de
  session du récepteur.
- `F-r2/net.out`, `F-r3/net.out`, `F-r4/net.out` : identiques octet pour octet à `diag/net.csv`.
- Dans les dossiers de cadrage : `analyse/` (analyse lab-frame des mires du cadrage, hors sujet
  FF1), journaux et bilans de `lab-tx`.

## Note du 2026-12-07 : retrait du tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le caractère U+2014 (tiret cadratin) a été remplacé
par un trait d'union dans les fichiers texte de ce dossier : 28 pièces (sorties de `fast-decode`,
bilans et journaux de l'émetteur, contrôles et cadrages, `cadrages.csv`,
`session_verrouillee/controle_T8_deverr.out`) et ce fichier. Ces 28 pièces ne sont donc plus
identiques octet pour octet aux sorties d'origine : elles n'en diffèrent que par ce caractère (tiret
entouré d'espaces remplacé par un trait d'union entouré d'espaces, tiret isolé par un trait
d'union). Les versions d'origine restent dans le dossier de séance (hors dépôt) et dans l'historique
du dépôt (commit `c694979` et antérieurs). `SHA256SUMS` a été recalculé le même jour (mêmes
fichiers, même ordre, même format). Les bruts (`luma.raw`, non copiés) ne sont pas concernés.
