# Essai croisé émetteur / récepteur FF1 (intégration des lots L5 et L6, ADR 0012)

Date : 2026-12-04. **SIMULATION** : la caméra est synthétique (`vq-sim`, non calibrée sur le
Galaxy S24+ ni sur l'écran) ; aucune trame FF1 n'a encore été filmée par un téléphone. Ces pièces
établissent que les DEUX BINAIRES du produit s'emboîtent et que la chaîne logicielle complète
reconstruit le fichier ; elles ne disent rien du canal optique réel. Durées murales : PC partagé
de 32 fils, **machine chargée** (autres travaux et compilations en cours).

## Chaîne exercée

`tools/ff1_croise.sh` (dépôt) :

1. fichier pseudo-aléatoire déterministe, SHA-256 ;
2. `vorqalux-tx send <fichier> --profile fast --code C --hold H --module M --offscreen tx
   --screen LxH --store raw --states N --loop --txlog tx_txlog.jsonl --report tx_report.json`
   (VRAI émetteur, chemin hors écran du lot L5 : même producteur, même rendu, même fil de
   pré-calcul, même journal qu'à l'écran ; horloge de présentation simulée, non cadencée) ;
3. `vorqalux fast-synth --capture cap --emitted tx --emitted-txlog tx_txlog.jsonl --sensor …`
   (caméra synthétique du lot L6 : 30 i/s, obturateur déroulant 6,54 ms, pose 8 ms, échelle
   1,047 px capteur par px écran, roulis 0,4°, lacet et tangage, flou, bruit, vignetage, dérive
   de 0,5 px/s ; elle filme les images exactes de l'émetteur, présentation par présentation selon
   son journal, chaque image relue contrôlée par son SHA-256) → jeu `vqlab-capture-1` ;
4. `vorqalux fast-decode --capture cap --out dec --expect-sha256 <SHA-256>` (VRAI récepteur
   hors ligne du lot L6) ;
5. `tools/ff1_croise_txlog.py` : cadence calculée sur le journal de l'émetteur, état affiché
   retrouvé pour chaque état décodé (compteur du bandeau), étiquette des deux côtés.

`campagne.sh` : les six essais ci-dessous (dossier de travail hors dépôt, supprimé ensuite ;
images brutes, `luma.raw` et fichiers reconstruits supprimés dès qu'inutiles par le script).
`agrege.py` : copie des pièces et `essai_croise.csv`. `prevision/` : `vorqalux fast-logical
--json` sans perte, mêmes taille, code, ε = 10 % et W = 128 (CALCUL du transport).

## Résultats (`essai_croise.csv`)

| Essai | Écran → capteur | Code, tenue | Fichier | Images (perdues) | États décodés / jamais | Blocs perdus | Utile (Kio/s) | Prévision | Écart | Cadence reçue / journal | Recoupement | SHA-256 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `pleine_R_t8` | 3200×2000 → 3840×2160, M = 20 | 1 (R), 8 | 9 Mio | 320 (0) | 160 / 0 | 0 | **973,5** | 980,4 | − 0,71 % | 14,953 / 15,000 | 160 / 160 | identique |
| `pleine_T_t8` | idem | 3 (T), 8 | 12 Mio | 320 (0) | 160 / 0 | 0 | **1 298,0** | 1 307,2 | − 0,71 % | 14,953 / 15,000 | 160 / 160 | identique |
| `pleine_R_t6` | idem | 1 (R), **6** | 11 Mio | 293 (0) | 195 / 0 | 0 | **1 299,7** | 1 309,8 | − 0,77 % | 19,931 / 20,000 | 195 / 195 | identique |
| `petit_final` | 1280×800 → 1408×880, M = 8 | 1, 8 | 300 Kio | 140 (0) | 70 / 0 | 0 | 82,6 | — | — | 14,892 / 15,000 | 70 / 70 | identique |
| `petit_c3_t6_drop10` | idem | 3, 6, 10 % d'images perdues | 300 Kio | 124 (12) | 86 / 4 | 4,65 % (8,89 % avec les états jamais décodés) | 130,4 | — | — | 19,924 / 20,000 | 86 / 86 | identique |
| `petit_c4_exp` | idem | **4 (expérimental)**, 8 | 300 Kio | 140 (0) | 70 / 0 | 0 | 125,0 | — | — | 14,892 / 15,000 | 70 / 70 | identique |

Lecture :

- Les deux binaires s'emboîtent sans adaptation de format : images brutes et index de
  l'émetteur, journal `vorqalux-ff1-txlog-1`, jeu `vqlab-capture-1`, options de code (codes 0 à 3
  par défaut des deux côtés ; code 4 avec `--experimental-codes` des deux côtés). La seule pièce
  ajoutée est le lecteur de l'émission enregistrée dans `fast-synth` (`--emitted`).
- Débit utile à − 0,7 / − 0,8 % de la prévision du transport sans perte, comme au lot L6 (− 0,4 à
  − 0,6 %, états produits par la caméra elle-même) : l'écart vient de la clôture du dernier état
  et de la première image. 1 024 Kio/s utiles dépassés par T en tenue 8 et par R en tenue 6 en
  SIMULATION ; non établi physiquement.
- Le journal de l'émetteur suffit à calculer la cadence (15,000 et 20,000 états/s : horloge
  SIMULÉE du chemin hors écran ; à l'écran, instants QPC réels) et à retrouver l'état affiché de
  chaque état décodé (100 %). La cadence estimée par le récepteur (pente des compteurs du bandeau
  sur les horodatages capteur) est 0,3 à 0,4 % sous celle du journal en pleine résolution (8 à
  10 s filmées) et 0,4 à 0,7 % sur les essais de ≈ 4 s ; cause non analysée (la dérive de 20 ppm
  de l'horloge simulée ne l'explique pas) ; sans conséquence sur le décodage, à garder en tête
  pour comparer les deux journaux.
- Le compteur initial 4 294 967 270 des essais « petit » reboucle au 26ᵉ état : une seule époque,
  aucun état perdu (rebouclage du compteur sur 32 bits exercé de bout en bout).
- 10 % d'images perdues en tenue 6 (1,5 image par état) : 4 états jamais vus, fichier complet
  quand même (la fontaine comble).
- Coûts (TEST, machine chargée, 32 fils) : front 391 à 415 ms par image en pleine résolution
  (dont marqueurs ≈ 290 à 300 ms, comme au lot L6), LDPC 57 à 90 ms par état ; caméra
  synthétique ≈ 300 à 333 s et décodage ≈ 188 à 201 s pour ≈ 300 images.

Binaires : les cinq premiers essais avec le `release` construit avant le dernier formatage
(`cargo fmt`) et le remplacement d'un test `!(hz > 0.0)` par `!hz.is_finite() || hz <= 0.0` dans
le lecteur de l'émission enregistrée (comportement identique sur ces entrées) ; `petit_final` avec
le `release` de l'arbre final.

Pièces par essai : `decode_summary.txt|json`, `decode_codes.csv`, `decode_etats.csv` (rapport de
`fast-decode`), `synth.json` (bilan et canal de la caméra), `tx_report.json` (bilan de
l'émetteur), `tx_txlog.jsonl` (journal complet de l'émetteur), `recoupement.json|csv`.

## Relecture adverse : ce qui a changé (2026-12-04)

- **Carrousel continu par défaut** de l'émetteur (`--loop` accepté, `--single-pass` pour un seul
  tour) : le script garde `--loop` explicite ; il accepte aussi `--start-s S` (arrivée de la
  caméra S secondes après la première image) et `--phase-ms MS` (phase de la caméra).
- Essais refaits après les corrections, binaires `release` de l'arbre corrigé (SIMULATION, petit
  format 1280 × 800 → 1408 × 880, M = 8 ; `relecture/essais_relecture.csv`, résumés
  `relecture/*/summary.txt` et recoupements) :
  - **plusieurs chunks et arrivée tardive** (configuration de la séance B, que l'essai croisé
    n'exerçait pas) : 600 000 octets = 3 chunks, code 3, tenue 8, caméra arrivée 2 s (30 états)
    après la première image, carrousel continu : **PASS**, SHA-256 identique, 100 états décodés,
    0 jamais décodé, 0 bloc perdu, premier compteur décodé = initial + 30 (rebouclé sur 32 bits) ;
  - **phase de la caméra** 0, 8, 16 et 25 ms (code 1, 300 Kio, 2 chunks) : **PASS** aux quatre,
    0 bloc perdu, 82,6 à 83,3 Kio/s ; la phase 0 n'est pas un cas défavorable mesurable dans ce
    canal (ce qui ne dit rien du canal réel).
- L'essai croisé est aussi un **test cargo** (`apps/desktop/tests/ff1_croise.rs` : vrai émetteur
  hors écran, caméra synthétique arrivée 0,5 s après la première image, `fast-decode
  --expect-sha256`, compteur initial rebouclé), dans la suite de non-régression.
- `fast-decode --expect-sha256` choisit désormais la session (une autre émission en tête de
  capture est listée, plus attachée) ; `--tag` ajouté.
