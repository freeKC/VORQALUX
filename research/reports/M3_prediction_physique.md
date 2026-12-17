# M3 : Prédiction par SIMULATION du premier transfert physique

Date : 2026-12-02. **Tout ce rapport est un résultat de SIMULATION** (canal optique synthétique
`vq-sim` + vrais `vq-sched`, `vq-phy`, `vq-rx`, et transport logique `vorqalux logical` pour
l'extrapolation 100 Mio). Aucun chiffre n'est une mesure physique sur un écran ou sur le
Galaxy S24+. Les conditions matérielles (écrans, modes caméra) sont celles relevées par
l'orchestrateur ; les grandeurs non mesurées sont marquées **HYPOTHÈSE**.

Sources simulées : `git HEAD 830d937` (copié par `git archive`) + les nouveaux fichiers de
`crates/sim/examples/prediction/`. Le même programme a aussi été compilé (`cargo check`) contre
l'arbre de travail du 2026-12-02 20 h 45, modifié en parallèle par d'autres agents : OK, mais les
exécutions ont toutes été faites sur `830d937`.

## 0. Réponses courtes

1. **Taux par voie** (référence : 1080p30, écran = 70 % de la largeur de l'image, flou σ = 1 px,
   bruit « typ », exposition 1/120 s) : chaque voie reçoit au moins une fois **95 à 100 %** des
   paquets émis en moyenne (0,94 à 1,00 selon la graine), sur les deux écrans (§4). Les voies de détail H/V/D décrochent quand le flou
   dépasse ≈ 1/4 de la macro-cellule projetée (σ/macro ≈ 0,25 : dégradé ; ≥ 0,33 : perdues) ;
   B tient jusqu'à σ/macro ≈ 0,45 et perd le verrouillage vers 0,5.
2. **Transitions** : 25 à 38 % des captures ont au moins une tuile « à cheval » (pureté < 0,9)
   sur une voie de détail, 0 à 34 % sur B ; aucune capture entièrement mélangée sur l'écran A, au plus 11 % sur l'écran B, à la
   référence. Une tuile reste décodable tant que l'état dominant fait ≥ 75 % de son signal ; en
   dessous (50–75 %) elle échoue le plus souvent (0,4 à 51 % de décodage selon écran et voie). Effet net : la couverture reste ≥ 0,94 sur toutes les voies
   (pertes toutes causes confondues), car chaque état est vu par 1,5 (détails) à 3 (B) captures (§5). **Fiabilité faible** :
   le balayage progressif du panneau n'est pas modélisé (§8).
3. **1 Mio (C = 4, K = 1025)** : B seule 215–231 s simulées ; B+H+V+D 45–48 s (§6).
   **100 Mio** (extrapolation logique, pertes indépendantes) : ≈ 6,3–6,8 h en B seule,
   ≈ 1,6–1,7 h en B+H+V+D à 2 % de pertes, ≈ 2,4–2,5 h à 5 %.
4. **Premier essai recommandé** : écran B externe 1920×1080 (pas de HDR), échelle 4
   automatique, voies B+H+V+D, cadence normale, capture 1920×1080 à 30 i/s, exposition 1/120 s
   (plage sûre simulée 2–33 ms), écran sur 70–90 % de la largeur de l'image, téléphone posé,
   mise au point verrouillée sur l'écran (§7).
5. **Non modélisé** : HDR et conversion SDR→HDR de Windows, gestion des couleurs, balayage
   progressif du panneau, sur-tension (overdrive), FRC, structure réelle des sous-pixels et moiré
   (seulement 2 exécutions approchées), PWM réel, mise au point non uniforme et distorsion,
   OIS/EIS, ISP réel (NR, accentuation, tonalité locale), AE dynamique, scintillement de
   l'éclairage, angle de vue, cadences réelles des horloges (§8).

## 1. Ce qui est réellement modélisé (lecture du code)

Chaîne exécutée par `crates/sim/examples/prediction/src/main.rs`, identique à `vorqalux sim`
(`apps/cli/src/sim.rs`) mais paramétrée pour le matériel réel :

- **Émetteur** : `TxSession::open_default` sur un vrai fichier, `Broadcaster` avec les tenues
  calculées comme `apps/desktop/src/cadence.rs` (`round(fréquence / cible)`, cibles 10/20 états/s
  en cadence normale, 5/10 en lente) : écran A 120 Hz → 12/6 ; écran B 74,973 Hz → 7/4
  (10,71 / 18,74 états/s). Canvas P0 placé à l'échelle entière maximale (A : 7, macro-cellule
  14 px ; B : 4, macro-cellule 8 px), fond 0,5. Fréquence non entière acceptée (la commande
  `vorqalux sim` refuse 74,973 Hz).
- **Écran** (`crates/sim/src/display.rs`) : codage sRGB 8 bits, courbe du panneau (gamma 2,2),
  pic 0,85, noir 0,004, réponse exponentielle des pixels (τ = 3 ms), rafraîchissements manqués
  (0,2 %). **Toute la dalle change d'état au même instant** (début du rafraîchissement).
- **Mélange temporel** : chaque ligne capteur intègre sa fenêtre
  `[t0 + y·readout/H, + exposition]` sur les présentations qu'elle recouvre, avec l'historique
  de réponse des pixels (`DisplayModel::exposure_weights`). C'est ce qui produit l'exposition à
  cheval sur un changement d'état, l'obturateur déroulant qui traverse une transition et le
  repliement 20 états/s ↔ 30 i/s.
- **Géométrie / optique / capteur** (`channel.rs`) : homographie d'un écran plan vu par un
  sténopé (HFOV 70°, roulis 2°, lacet 6°, tangage −4° par défaut), intégration surfacique exacte
  des pixels écran, PSF gaussienne en lumière linéaire, vignettage, gradients, lumière parasite
  statique (préréglage `typical_phone`), bruit grenaille + lecture, courbe sRGB, 8 bits.
  Facultatif : sous-pixels RGB + Bayer + ISP (`structured=1`), PWM, bougé à vitesse constante.
- **Horloge caméra** (`clock.rs`) : 30,000 ou 60,000 i/s, gigue 0,3 ms, pertes Gilbert-Elliott
  du préréglage `typical_phone` (0,2 % en régime bon, rafales), doublons 0,2 %.
- **Réception** : `Demodulator` avec la configuration de l'application (`DemodConfig::default`,
  comme `crates/ffi/src/session/mod.rs`), puis `RxDriver` (récepteur persistant, confirmation
  automatique du manifeste, SHA-256 final relu) en mode `transfer`.

Mesures ajoutées par le programme (vérité terrain du simulateur) :

- **couverture** d'une voie = paquets distincts validés (RS + CRC) / paquets émis pendant la
  fenêtre d'observation ; chaque paquet validé est rapproché du mot réellement émis dans sa
  tuile (un paquet validé sans mot correspondant compterait comme erreur non détectée) ;
- **pureté** d'une tuile pour une voie = part du signal de la tuile (poids temporels sommés sur
  toutes ses lignes capteur) venant de l'état dominant de la voie ; elle capte le mélange pendant
  l'exposition et le découpage spatial de la tuile par l'obturateur déroulant ;
- **capture à cheval** pour une voie = au moins une tuile de pureté < 0,9.

## 2. Conditions simulées

| Grandeur | Valeur de référence | Variations | Statut |
|---|---|---|---|
| Écran A | 3200×2000, 120,000 Hz, échelle 7, tenues 12/6 | - | relevé (le relevé M3_desktop donne 119,99988 Hz) |
| Écran B | 1920×1080, 74,973 Hz, échelle 4, tenues 7/4 | - | relevé |
| Capteur | 1920×1080 à 30 i/s | 3840×2160 à 30 i/s ; 1920×1080 à 60 i/s | modes relevés |
| Rolling shutter (readout) | 20 ms (1080p30), 28 ms (2160p30), 12 ms (1080p60) | 5, 10, 30 ms | **HYPOTHÈSE** (S24+ non mesuré) |
| Exposition | 1/120 s | 85 µs, 1 ms, 1/480, 1/240, 1/60 s, 33 ms | plage relevée 85 µs – 100 ms |
| Bruit | « typ » : 6000 e⁻, lecture 0,002 à 1/120 s | « low » 20 000 e⁻/0,001 ; « high » 1500 e⁻/0,006 | **HYPOTHÈSE** ; couplé à l'exposition (puits ∝ exposition, lecture ∝ 1/exposition) |
| Occupation | écran entier = 70 % de la largeur de l'image | 50, 60, 80, 90 % | consigne |
| Flou | σ = 1,0 px caméra | 0,5 à 3,0 (1080p) ; 2 à 4 (2160p) | - |
| Réponse des pixels | τ = 3 ms | 0,5 ms, 10 ms | **HYPOTHÈSE** |
| Panneau | gamma 2,2, noir 0,004, pic 0,85 | γ 1,8 ; γ 2,6 ; noir 0,03 + pic 0,6 | sensibilité, pas un modèle du HDR |
| Pose | 2°/6°/−4° | 12°/25°/−15° | - |
| Bougé | aucun | 40/−25, 150/−100, 400/−250 px/s | - |
| Fichier | 1 Mio pseudo-aléatoire (splitmix64, graine 20261202, SHA-256 `3490dacf…5764`), C = 4, K = 1025 | - | - |

Graines : 1, 2, 3, 4 pour les taux (elles changent bruit, pertes **et phases** écran/caméra :
phase écran = frac(graine·0,618…)/fréquence, phase caméra = 0,25 s + frac(graine·0,414…)/fps) ;
1 et 2 pour les transferts ; 7 pour le transport logique.

## 3. Commandes exactes

Calcul sur le serveur Linux ai1 (Debian, 8 cœurs), répertoire séparé `~/vorqalux-sim`, Rust
1.100.1 de la chaîne déjà installée (lecture seule), `CARGO_HOME` et `CARGO_TARGET_DIR` propres,
4 processus mono-thread (`RAYON_NUM_THREADS=1`, `nice 10`). Rien n'a été touché dans
`~/vorqalux` (test 100 Gio en cours).

```sh
# Poste Windows (Git Bash), racine du dépôt
git archive HEAD | ssh ai1 'tar -x -C ~/vorqalux-sim/src'
tar -c crates/sim/examples/prediction | ssh ai1 'tar -x -C ~/vorqalux-sim/src'

# ai1 (~/vorqalux-sim/env.sh : PATH vers la chaîne 1.100.1, CARGO_HOME=~/vorqalux-sim/cargo-home,
# CARGO_TARGET_DIR=~/vorqalux-sim/target, CARGO_BUILD_JOBS=4)
source ~/vorqalux-sim/env.sh
cd ~/vorqalux-sim/src/crates/sim/examples/prediction
cargo build --release --offline
bash campaign.sh $CARGO_TARGET_DIR/release/vq-prediction ~/vorqalux-sim/campaign 4
python3 summarize.py ~/vorqalux-sim/campaign/results.jsonl > summary.md

# Extrapolation logique (binaire de la CLI construit via le même paquet)
cargo build --release --offline -p vorqalux --bin vorqalux
vorqalux logical <fichier> --store st --lanes {b|bhvd} --loss {0.01|0.02|0.05} \
  --p0-rates --workers 0 --seed 7 --progress 0 --json
```

Une exécution isolée : `vq-prediction screen=B res=1080 fps=30 occ=0.7 sigma=1.0 seed=1
seconds=4 work=<dir>` (une ligne JSON ; clés dans `Cfg::parse`).

Campagne : 448 exécutions (438 « taux » de 4 s simulées, 1 s pour l'échantillonnage physique,
et 10 transferts complets), 106 938 captures simulées, 4 487 184 paquets validés, 12,73 h de
temps mur cumulé (≈ 3,5 h réelles sur 4 processus). Temps mur moyen par capture, un thread :
écran A 1080p30 0,52 s, 2160p30 0,91 s ; écran B 1080p30 0,30 s, 2160p30 0,81 s ;
échantillonnage physique (écran B) 21–22 s ; sur l'écran A il coûte 37 s par capture (essai
préalable) et n'a pas été lancé.

Fichiers : `crates/sim/examples/prediction/{Cargo.toml, Cargo.lock, src/main.rs, campaign.sh,
summarize.py}` ; résultats bruts `results/results.jsonl` (SHA-256
`d8efe32e8006a0171d1130411a100fc6747242718b284e587a1174c3370a4b7b`), tableaux complets
`results/summary.md`, rapports logiques `results/logical/*.json`. Le paquet est autonome (sa
propre racine `[workspace]`) : aucun manifeste du dépôt n'a été modifié, `cargo metadata` du
workspace principal liste toujours les 10 mêmes paquets.

Particularité : la configuration « occ = 0,5, σ = 2,0 » figure deux fois dans `campaign.sh` ; elle
a été exécutée deux fois par graine avec des résultats identiques (simulation déterministe),
d'où « 8 » graines dans `summary.md`.

## 4. Question 1 : taux de paquets valides par voie

Couverture = part des paquets émis reçus au moins une fois (moyenne sur 4 graines, min–max
entre parenthèses dans `results/summary.md`). Paquets émis par seconde : écran A 180 (B) +
3 × 360 = 1260 ; écran B 192,8 + 3 × 337,4 = 1205.

### 4.1 Occupation et mode de capture (σ = 1 px caméra, bruit typ, 1/120 s)

| Écran | Mode | Occupation | Macro-cellule (px caméra, mesurée) | B | H | V | D | Distincts/s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | 1080p30 | 0,5 | 4,2 | 0,99 | 0,92 | 0,92 | 0,73 | 1103 |
| A | 1080p30 | 0,6 | 5,0 | 0,99 | 0,94 | 0,93 | 0,99 | 1206 |
| A | 1080p30 | 0,7 | 5,9 | 0,99 | 0,99 | 0,98 | 0,99 | 1242 |
| A | 1080p30 | 0,8 / 0,9 | 6,7 / 7,5 | 0,99 | 0,99 | 0,99 | 0,99 | 1246 |
| A | 2160p30 | 0,5 à 0,9 | 8,4 à 15,1 | 0,99 | 0,99 | 0,99 | 0,99 | 1248–1249 |
| A | 1080p60 | 0,5 | 4,2 | 1,00 | 0,94 | 0,93 | 0,81 | 1144 |
| A | 1080p60 | 0,7 | 5,9 | 1,00 | 1,00 | 0,99 | 1,00 | 1253 |
| B | 1080p30 | 0,5 | 4,0 | 0,99 | 0,86 | 0,84 | 0,24 | 846 |
| B | 1080p30 | 0,6 | 4,8 | 0,99 | 0,93 | 0,93 | 0,99 | 1151 |
| B | 1080p30 | 0,7 | 5,6 | 0,99 | 0,98 | 0,95 | 0,99 | 1178 |
| B | 1080p30 | 0,8 / 0,9 | 6,4 / 7,2 | 0,99 | 0,99 | 0,99 | 0,99 | 1194 |
| B | 2160p30 | 0,5 à 0,9 | 8,0 à 14,3 | 0,99 | 0,99 | 0,99 | 0,99 | 1193 |
| B | 1080p60 | 0,5 | 4,0 | 1,00 | 0,91 | 0,90 | 0,31 | 909 |
| B | 1080p60 | 0,7 | 5,6 | 1,00 | 0,99 | 0,96 | 1,00 | 1189 |

100 % des captures verrouillées dans toutes ces lignes.

### 4.2 Flou (σ en px caméra)

| Écran | Mode, occupation (macro) | σ | B | H | V | D | Verrouillage |
|---|---|---:|---:|---:|---:|---:|---:|
| A | 1080p30, 0,7 (5,9 px) | 0,5 / 1,0 | 0,99 | 0,99 | 0,98–0,99 | 0,99 | 100 % |
| A | idem | 1,5 | 0,99 | 0,92 | 0,92 | 0,84 | 100 % |
| A | idem | 2,0 | 0,99 | 0,14 | 0,17 | 0,00 | 100 % |
| A | idem | 2,5 | 0,97 | 0,00 | 0,00 | 0,00 | 100 % |
| A | idem | 3,0 | 0,85 | 0,00 | 0,00 | 0,00 | 70 % |
| A | 1080p30, 0,5 (4,2 px) | 0,5 / 1,0 / 1,5 / 2,0 | 0,99 / 0,99 / 0,99 / 0,96 | 0,99 / 0,92 / 0,01 / 0 | 0,98 / 0,92 / 0 / 0 | 0,99 / 0,73 / 0 / 0 | 100 % |
| A | 2160p30, 0,7 (11,7 px) | 1 / 2 / 3 / 4 | 0,99 | 0,99 / 0,99 / 0,93 / 0,35 | 0,99 / 0,99 / 0,93 / 0,37 | 0,99 / 0,99 / 0,98 / 0,00 | 100 % |
| B | 1080p30, 0,7 (5,6 px) | 0,5 / 1,0 | 0,99 | 0,98–0,99 | 0,95–0,99 | 0,99 | 100 % |
| B | idem | 1,5 | 0,99 | 0,89 | 0,89 | 0,51 | 100 % |
| B | idem | 2,0 | 0,99 | 0,04 | 0,03 | 0,00 | 100 % |
| B | idem | 2,5 | 0,99 | 0,00 | 0,00 | 0,00 | 100 % |
| B | idem | 3,0 | 0,40 | 0,00 | 0,00 | 0,00 | 23 % |
| B | 1080p30, 0,5 (4,0 px) | 0,5 / 1,0 / 1,5 / 2,0 | 0,99 / 0,99 / 0,99 / 0,90 | 0,99 / 0,86 / 0 / 0 | 0,97 / 0,84 / 0 / 0 | 0,99 / 0,24 / 0 / 0 | 99–100 % |
| B | 2160p30, 0,7 (11,2 px) | 1 / 2 / 3 / 4 | 0,99 | 0,99 / 0,99 / 0,92 / 0,13 | 0,99 / 0,99 / 0,92 / 0,15 | 0,99 / 0,99 / 0,94 / 0,00 | 100 % |

### 4.3 Bruit, exposition, rolling shutter (1080p30, occupation 0,7, σ = 1)

| Variation | A : B / H / V / D | B : B / H / V / D |
|---|---|---|
| bruit low | 0,99 / 0,99 / 0,99 / 0,99 | 0,99 / 0,99 / 0,98 / 0,99 |
| bruit high | 0,99 / 0,98 / 0,94 / 0,99 | 0,99 / 0,97 / 0,93 / 0,99 |
| occupation 0,5 + bruit low | 0,99 / 0,92 / 0,92 / 0,95 | 0,99 / 0,89 / 0,89 / 0,75 |
| occupation 0,5 + bruit high | 0,99 / 0,73 / 0,71 / 0,00 | 0,99 / 0,36 / 0,34 / 0,00 |
| exposition 85 µs | 0,99 / 0 / 0 / 0 | 0,96 / 0 / 0 / 0 |
| exposition 1 ms | 1,00 / 0,96 / 0,93 / 0,95 | 0,99 / 0,95 / 0,93 / 0,88 |
| exposition 2,08 ms (1/480) | 1,00 / 0,98 / 0,94 / 0,99 | 0,99 / 0,96 / 0,93 / 0,99 |
| exposition 4,17 ms (1/240) | 1,00 / 0,99 / 0,96 / 0,99 | 0,99 / 0,97 / 0,94 / 0,99 |
| exposition 16,7 ms (1/60) | 0,99 / 0,99 / 0,98 / 0,99 | 0,99 / 0,98 / 0,97 / 0,99 |
| exposition 33 ms | 0,99 / 0,98 / 0,97 / 0,99 | 0,99 / 0,98 / 0,96 / 0,99 |
| readout 5 / 10 / 30 ms | 0,99–1,00 / 0,99 / 0,97–0,98 / 0,99 | 0,99 / 0,98 / 0,95 / 0,99 |

L'écroulement des détails à 85 µs vient du couplage bruit/exposition supposé (puits effectif de
61 e⁻) : c'est une conséquence de l'HYPOTHÈSE de bruit, pas d'un effet temporel.

### 4.4 Autres sensibilités (1080p30, occupation 0,7, σ = 1)

| Variation | A : B / H / V / D | B : B / H / V / D |
|---|---|---|
| bougé 40/−25 px/s | 0,99 / 0,99 / 0,97 / 0,99 | 0,99 / 0,98 / 0,95 / 0,99 |
| bougé 150/−100 px/s | 0,99 / 0,99 / 0,96 / 0,99 | 0,99 / 0,97 / 0,94 / 0,99 |
| bougé 400/−250 px/s | 0,99 / 0,93 / 0,93 / 0,98 | 0,99 / 0,91 / 0,93 / 0,97 |
| inclinaison 12°/25°/−15° (macro 5,5 / 5,2 px) | 0,99 / 0,95 / 0,96 / 0,98 | 0,99 / 0,94 / 0,95 / 0,96 |
| réponse 0,5 ms / 10 ms | 0,99 / 0,99 / 0,98 / 0,99 ; 1,00 / 0,98 / 0,96 / 0,99 | 0,99 / 0,98 / 0,95 / 0,99 ; 0,99 / 0,98 / 0,94 / 0,99 |
| panneau γ 1,8 / γ 2,6 / noir 0,03 + pic 0,6 | 0,99 / 0,99 / 0,96–0,98 / 0,99 | 0,99 / 0,98 / 0,94–0,95 / 0,99 |
| PWM 240 Hz (1 graine) | 0,97 / 0,97 / 0,95 / 0,97 | 0,98 / 0,97 / 0,94 / 0,97 |
| sous-pixels + Bayer + ISP (2 graines, 1 s) | NOT RUN (37 s/capture) | 1,00 / 1,00 / 0,99 / 1,00 |
| idem + PWM 240 Hz (2 graines, 1 s) | NOT RUN | 1,00 / 1,00 / 0,99 / 1,00 |
| B seule | 0,99 / – / – / – | 0,99 / – / – / – |
| cadence lente | 1,00 / 0,99 / 0,99 / 0,99 (625 distincts/s) | 1,00 / 0,99 / 0,96 / 0,99 (658 distincts/s) |

Aucune régression de B quand les détails sont émis : couverture B 0,99 avec ou sans détails, à
la référence comme à occupation 0,5 / σ = 2 (0,96 BHVD contre 0,97 B seule sur A ; 0,90 contre
0,92 sur B : écart de l'ordre de la dispersion entre graines).

**Erreurs non détectées** : 0 paquet validé (RS + CRC) ne correspondant à aucun mot émis, sur
4 487 184 paquets validés.

## 5. Question 2 : images à cheval sur une transition

### 5.1 Part des captures concernées (référence 1080p30, occupation 0,7, par graine)

Format : captures à cheval / captures entièrement mélangées / tuiles de pureté < 0,9 /
couverture.

| Écran | Graine | B | H | V | D |
|---|---:|---|---|---|---|
| A | 1 | 0,34 / 0 / 0,224 / 0,974 | 0,34 / 0 / 0,224 / 0,966 | 0,34 / 0 / 0,224 / 0,951 | 0,34 / 0 / 0,224 / 0,966 |
| A | 2 | 0,00 / 0 / 0,000 / 1,000 | 0,33 / 0 / 0,218 / 1,000 | 0,33 / 0 / 0,218 / 0,987 | 0,33 / 0 / 0,218 / 1,000 |
| A | 3 | 0,33 / 0 / 0,170 / 1,000 | 0,33 / 0 / 0,170 / 0,987 | 0,33 / 0 / 0,170 / 0,975 | 0,33 / 0 / 0,170 / 0,987 |
| A | 4 | 0,00 / 0 / 0,000 / 1,000 | 0,33 / 0 / 0,208 / 1,000 | 0,33 / 0 / 0,208 / 0,988 | 0,33 / 0 / 0,208 / 1,000 |
| B | 1 | 0,22 / 0,06 / 0,115 / 0,976 | 0,38 / 0,11 / 0,200 / 0,966 | 0,38 / 0,11 / 0,200 / 0,936 | 0,38 / 0,11 / 0,200 / 0,973 |
| B | 2 | 0,18 / 0,02 / 0,092 / 1,000 | 0,28 / 0,01 / 0,165 / 0,995 | 0,28 / 0,01 / 0,165 / 0,962 | 0,28 / 0,01 / 0,165 / 1,000 |
| B | 3 | 0,13 / 0 / 0,090 / 1,000 | 0,25 / 0 / 0,168 / 0,978 | 0,25 / 0 / 0,168 / 0,947 | 0,25 / 0 / 0,168 / 0,987 |
| B | 4 | 0,16 / 0 / 0,097 / 1,000 | 0,26 / 0 / 0,160 / 0,989 | 0,26 / 0 / 0,160 / 0,965 | 0,26 / 0 / 0,160 / 1,000 |

- **Écran A (120 Hz, caméra 30,000 i/s)** : les deux horloges sont commensurables dans la
  simulation, la phase est figée pendant toute l'exécution. Selon la phase, les transitions de B
  tombent soit dans 1/3 des captures, soit **toujours dans le temps mort** entre deux captures
  (33,3 ms de période pour 28,3 ms d'exposition + lecture) : 0 % de captures à cheval sur B
  (graines 2 et 4). Les détails sont touchés dans 1/3 des captures quelle que soit la phase.
  Sur le matériel, avec 119,99988 Hz (relevé) et une caméra à exactement 30 i/s, la phase
  relative dériverait d'un cycle en ≈ 2,3 h (calcul : 1 / |4 × 30 − 119,99988| Hz) : quasi
  figée pendant un transfert. Seules 4 phases ont été échantillonnées ; aucune n'a fait chuter
  la couverture sous 0,95.
- **Écran B (74,973 Hz)** : rapport non entier (2,499 rafraîchissements par image) : la phase
  tourne, 13–22 % des captures sont à cheval sur B, 25–38 % sur les détails ; quelques captures
  (jusqu'à 11 %) sont mélangées sur toutes leurs tuiles.
- Exposition 33 ms : 65 à 69 % (moyennes par écran) de captures à cheval sur les détails et jusqu'à 67 % de
  captures entièrement mélangées (écran A, graines 3 et 4), couverture pourtant 0,96–0,99.
  Réponse des pixels 10 ms : captures à cheval ×2 (B 0,32–0,33 ; détails 0,55–0,67), couverture
  inchangée.

### 5.2 Effet sur le décodage d'une tuile

Taux de décodage selon la pureté de la tuile, sur les exécutions où la voie décode ≥ 95 % de
ses tuiles pures (pour isoler l'effet temporel du flou et du bruit) :

| Écran | Voie | ≥ 0,98 | 0,90–0,98 | 0,75–0,90 | 0,50–0,75 |
|---|---|---:|---:|---:|---:|
| A | B | 0,999 | 0,999 | 0,999 | 0,389 |
| A | H | 0,997 | 0,996 | 0,975 | 0,287 |
| A | V | 0,989 | 0,983 | 0,961 | 0,289 |
| A | D | 0,997 | 0,996 | 0,992 | 0,318 |
| B | B | 1,000 | 1,000 | 0,997 | 0,534 |
| B | H | 0,992 | 0,990 | 0,963 | 0,393 |
| B | V | 0,980 | 0,972 | 0,957 | 0,391 |
| B | D | 0,998 | 0,998 | 0,990 | 0,420 |

(Effectifs : 23 000 à 390 000 tuiles par case ; détails dans `results/summary.md` et
`results/results.jsonl`.) À la référence seule, la classe 0,50–0,75 représente 5,4–5,5 % des
tuiles de B et 9,5–11 % des tuiles de détail ; elle y décode à 0,4–6,6 % (écran A) et 30–51 %
(écran B).

**Conclusion simulée** : un mélange ≤ 25 % est sans effet ; au-delà la tuile est perdue, mais
l'obturateur déroulant ne mélange qu'une bande de tuiles par capture et la suivante voit ces
tuiles propres. La couverture reste ≥ 0,94 (toutes causes confondues) à la référence.
Les voies de détail (20 états/s vus à 30 i/s, soit 1,5 capture par état) sont les plus exposées
(V : 0,936–0,988). Cette conclusion dépend directement de l'hypothèse d'une dalle qui change
d'un bloc (§8) : **à vérifier sur le matériel avant de la tenir pour acquise**.

## 6. Question 3 : temps simulé pour recevoir 1 Mio

Transferts complets jusqu'au SHA-256 final relu (`mode=transfer`, 1080p30, `max_seconds=900`) :

| Écran | Configuration | Graine | Statut | Temps simulé | Chunks vérifiés à (s) | Captures |
|---|---|---:|---|---:|---|---:|
| A | B seule | 1 | PASS, SHA exact | 230,7 s | 48,7 ; 109,1 ; 169,8 ; 230,7 | 6866 |
| A | B+H+V+D | 1 | PASS | 48,3 s | 24,6 ×3 ; 48,3 | 1430 |
| A | B+H+V+D | 2 | PASS | 48,2 s | 24,7 ×3 ; 48,2 | 1432 |
| A | B+H+V+D, cadence lente | 1 | PASS | 96,8 s | 48,7 ×3 ; 96,8 | 2876 |
| A | B+H+V+D, occupation 0,5, σ = 2 (détails perdus) | 1 | PASS | 426,5 s | 257,1 ; 322,5 ; 384,5 ; 426,5 | 12 678 |
| B | B seule | 1 | PASS | 215,3 s | 45,4 ; 101,8 ; 158,6 ; 215,3 | 6413 |
| B | B+H+V+D | 1 | PASS | 45,0 s | 26,3 ×3 ; 45,0 | 1335 |
| B | B+H+V+D | 2 | PASS | 45,0 s | 26,4 ×3 ; 45,0 | 1339 |
| B | B+H+V+D, cadence lente | 1 | PASS | 96,8 s | 45,4 ×3 ; 96,8 | 2877 |
| B | B+H+V+D, occupation 0,5, σ = 2 | 1 | PASS | 447,5 s | 275,5 ; 330,7 ; 389,1 ; 447,5 | 13 298 |

Lecture :
- B+H+V+D est ×4,8 plus rapide que B seule. Avec C = 4, chaque voie part d'un bloc différent ;
  les détails finissent leur bloc en ≈ 25 s, B le sien en ≈ 45–48 s, qui fixe la fin.
- Borne théorique sans perte d'un cycle complet de B (`cycle_slots` = 43 759 slots) : 243 s
  sur A, 227 s sur B ; B seule finit avant le cycle complet (toutes les réparations ne sont pas
  nécessaires).
- Quand les détails sont illisibles et que B ne voit que 90–96 % de ses paquets, le temps
  **double** (426–448 s) : un symbole exige ses 8 fragments, et 0,956⁸ ≈ 0,70.

**Ordre de grandeur 100 Mio** : extrapolation par le transport LOGIQUE (pas de canal optique),
pertes de paquets indépendantes ajustées sur les couvertures simulées ci-dessus, rapport de
cadences P0 2:1 (`--p0-rates`), conversion en secondes à 180 paquets/s de B (écran A) ou
192,8 (écran B). Fichier de 104 857 600 octets (C = 400, K = 1026 ; contenu aléatoire
`/dev/urandom`, SHA-256 `ce13d9cb…a960`, supprimé après usage).

| Fichier | Voies | Pertes | Slots de B | Écran A | Écran B |
|---|---|---:|---:|---:|---:|
| 1 Mio (contrôle) | B | 1 % | 42 352 | 235,3 s (optique : 230,7 s) | 219,7 s (optique : 215,3 s) |
| 1 Mio (contrôle) | B+H+V+D | 2 % | 9 072 | 50,4 s (optique : 48,3 s) | 47,1 s (optique : 45,0 s) |
| 1 Mio | B+H+V+D | 5 % | 13 392 | 74,4 s | 69,5 s |
| 100 Mio | B | 1 % | 4 377 936 | 24 322 s ≈ 6,8 h | 22 709 s ≈ 6,3 h |
| 100 Mio | B+H+V+D | 2 % | 1 092 912 | 6 072 s ≈ 1,7 h | 5 669 s ≈ 1,6 h |
| 100 Mio | B+H+V+D | 5 % | 1 639 200 | 9 107 s ≈ 2,5 h | 8 503 s ≈ 2,4 h |

Le contrôle 1 Mio concorde à 2–5 % avec la boucle optique. Limites : pertes indépendantes
(l'optique perd par tuiles et par captures entières), rapport de cadences 2:1 alors que l'écran
B a 7/4 = 1,75:1, aucune dérive de mise au point ni fatigue sur 2 h.

## 7. Question 4 : réglages recommandés pour le premier essai

| Réglage | Recommandation | Justification simulée | Repli |
|---|---|---|---|
| Écran | **B externe 1920×1080, 74,973 Hz** | même rendement simulé que A (1178 contre 1242 paquets distincts/s ; 1 Mio en 45 s contre 48 s) et pas de HDR, que le simulateur ne sait pas représenter | A seulement **HDR désactivé** |
| Échelle | automatique maximale (B : 4, macro 8 px écran ; A : 7) | le rendement dépend des pixels caméra par macro-cellule ; réduire l'échelle équivaut à reculer | - |
| Voies | **B+H+V+D** | ×4,8 sur 1 Mio, aucune régression de B observée | B seule si les détails restent < 0,5 |
| Cadence | **normale** (B 10,7/s, détails 18,7/s sur l'écran B) | la lente divise le débit par 2 (96,8 s contre 45 s) sans gain de couverture ; elle n'aide pas quand le flou est en cause (occupation 0,5, σ = 2 : détails 0 dans les deux cadences) | lente si le matériel montre bien plus de captures mélangées que prévu (balayage du panneau non modélisé) |
| Mode caméra | **1920×1080 à 30 i/s** (défaut de l'application) | couverture ≥ 0,95 sur les 4 voies à occupation ≥ 0,7 et σ ≤ 1 | **3840×2160 à 30 i/s** si les détails décrochent : macro-cellule doublée, toutes voies ≥ 0,99 de 50 à 90 % d'occupation, détails jusqu'à σ = 2 px 4K ; 1080p60 n'apporte rien de mesurable ici |
| Exposition | **1/120 s** (8,3 ms) ; plage sûre simulée 2 à 33 ms | 85 µs : détails à 0 ; 1 ms : D 0,88 sur l'écran B | 1/240 s si le bougé est visible |
| Occupation / distance | écran entier sur **70 à 90 %** de la largeur de l'image (macro-cellule ≥ 5,6 px caméra) ; jamais sous 60 % | à 50 % : D 0,24 (écran B) / 0,73 (A) même avec σ = 1 | 4K si l'on ne peut pas s'approcher |
| Tenue | téléphone **posé** (support), écran de face | bougé ≤ 150 px/s sans effet notable ; 400 px/s : détails 0,91–0,98 ; forte inclinaison : détails 0,94–0,98 | - |
| Mise au point | verrouiller l'AF sur l'écran (toucher l'aperçu) | le flou est le premier facteur de décrochage | - |

Distance indicative (calcul géométrique, HFOV supposé 70° comme dans la simulation, à
confirmer par l'aperçu) : largeur vue = 2·d·tan 35° ≈ 1,40·d ; pour qu'un écran de largeur L
occupe 70 % de l'image, d ≈ L / 0,98. La taille physique des écrans n'est pas connue de ce
rapport ; régler par l'aperçu (indicateur de macro-cellule de l'application, ≥ 5,6 px visé).

**Seuils de décrochage simulés** (ratio σ / macro-cellule en px caméra) :

| Voies | Bon (couverture ≥ 0,95) | Dégradé | Perdu |
|---|---|---|---|
| H, V, D | σ/macro ≤ 0,17 (1080p : σ 1,0 à 5,9 px ; 4K : σ 2,0 à 11,7 px) | ≈ 0,24–0,27 (H/V 0,84–0,93, D 0,24–0,98) | ≥ 0,33 (couverture ≤ 0,37, D à 0) |
| B | σ/macro ≤ 0,45 (σ 2,5 à 5,6–5,9 px) | ≈ 0,48–0,50 (0,90–0,96) | ≈ 0,51–0,54 : verrouillage 23–70 %, couverture 0,40–0,85 |

Autres seuils : macro-cellule < 5 px à σ = 1 → D dégradé (0,24–0,81) ; bruit « high » à 4 px →
D à 0 ; exposition < 1–2 ms (avec l'hypothèse de bruit) → détails dégradés, < 0,1 ms → perdus.

## 8. Question 5 : ce que le simulateur ne modélise pas (ou mal)

Effets susceptibles d'invalider la prédiction, du plus probable au moins probable :

1. **HDR actif sur l'écran A** : Windows compose le SDR dans un espace HDR (luminosité SDR,
   PQ/scRGB, mappage de tons, éventuellement gradation locale ou limitation automatique de
   luminosité). Le simulateur suppose sRGB → gamma fixe. Les étalons corrigent une courbe
   globale monotone fixe (les variations γ 1,8–2,6 et noir/pic n'ont rien changé), pas une
   tonalité locale ni variable dans le temps. **Non tranché** : essai HDR désactivé recommandé.
2. **Gestion des couleurs** (écran B : « gamut étendu imposé », gestion automatique) : en gris
   neutre l'effet attendu est une courbe de tonalité, non modélisée en dehors du gamma global.
3. **Balayage progressif du panneau** : un vrai panneau se met à jour ligne par ligne pendant
   ≈ une période de rafraîchissement ; le simulateur change toute la dalle au même instant. La
   géométrie des bandes mélangées (vitesse relative du balayage écran et de la lecture caméra,
   sens du téléphone) peut être très différente : **la §5 n'est pas fiable sur ce point**.
4. **Réponse réelle des pixels** : une seule exponentielle (τ supposé), ni sur-tension
   (overdrive), ni asymétrie montée/descente, ni dépendance au niveau de gris ; dalle A (LCD ou
   OLED) inconnue.
5. **Mise au point et optique** : PSF gaussienne uniforme ; pas de profondeur de champ variable
   avec l'inclinaison, de courbure de champ, de distorsion (homographie pure), d'aberration
   chromatique, de voile de diffusion. La relation σ ↔ distance ↔ réglage AF est inconnue : les
   seuils sont donnés en σ caméra, pas en centimètres.
6. **Chaîne ISP du S24+** : débruitage, accentuation, tonalité locale, mise à l'échelle depuis le
   capteur 50 Mpx (le flux 1080p est probablement sous-échantillonné, donc plus net que σ = 1 ?),
   approchés seulement dans 4 exécutions « sous-pixels + Bayer + ISP » d'une seconde sur
   l'écran B. Le mode 4K réel peut être plus ou moins net que « 2 × la 1080p ».
7. **Moiré** : absent du modèle par défaut (pixels pleins) ; l'échantillonnage physique (bandes
   RGB, Bayer réduite 2×2) n'a été exécuté que sur l'écran B, 2 graines × 1 s, sans
   dégradation. Structure PenTile/OLED non modélisée ; écran A non simulé (coût).
8. **PWM** : fréquence, profondeur et rapport cyclique réels inconnus ; un seul essai à 240 Hz
   par écran, sans effet notable.
9. **Bruit et exposition** : modèle de bruit et couplage exposition/gain supposés ; AE dynamique
   (pompage, verrouillage), quantification de l'exposition et ISO réels non modélisés.
10. **Rolling shutter** : temps de lecture du S24+ inconnu (20/28/12 ms supposés ; l'application
    enregistre `SENSOR_ROLLING_SHUTTER_SKEW`, à relever au premier essai).
11. **Horloges** : caméra à 30,000 i/s exactement, gigue 0,3 ms ; la cadence réelle, sa
    stabilité et donc la phase vis-à-vis de l'écran A (quasi figée, §5.1) sont inconnues.
    Images abandonnées par l'application (file « dernière image ») non modélisées ; le relevé
    M3_ffi_arm (autre agent) donne 8,8 ms de démodulation 1080p et 10,6 ms en 4K par image sur le
    S24+, ce qui laisse de la marge à 30 i/s.
12. **Présentation côté PC** : rafraîchissements manqués aléatoires à 0,2 % ; composition DWM,
    déchirement, VRR, surimpressions (curseur, notifications) non modélisés.
13. **Lumière ambiante** : additive et statique ; pas de reflets mobiles ni de scintillement
    100 Hz de l'éclairage secteur, pas de variation de luminance/gamma avec l'angle de vue.
14. **Stabilisation** (OIS/EIS) : non modélisée (l'application la coupe si possible) ; bougé
    seulement à vitesse constante, sans tremblement ni rotation.
15. **Thermique, batterie, interruptions** de l'application : hors champ.

Questions que ce simulateur ne peut pas trancher : effet du HDR et de la gestion des couleurs ;
géométrie réelle des transitions (balayage) ; distance réelle correspondant à σ ; netteté réelle
des modes 1080p et 4K du S24+.

## 9. Problèmes ouverts

- Les quatre phases écran/caméra échantillonnées par écran ne couvrent pas tout l'espace des
  phases ; pour l'écran A (phase quasi figée sur le matériel), une phase défavorable non
  échantillonnée reste possible.
- L'échantillonnage physique (moiré) n'a pas été simulé sur l'écran A (37 s par capture) et
  seulement 2 × 1 s sur l'écran B.
- L'extrapolation 100 Mio repose sur des pertes indépendantes ; une campagne optique 100 Mio n'est
  pas réalisable avec ce simulateur dans un délai raisonnable (≈ 0,3–0,5 s de calcul par capture).
- Premier essai physique : relever le readout réel, l'exposition et l'ISO effectifs, la
  macro-cellule mesurée et la couverture par voie de la trace JSONL, puis recaler les hypothèses
  de bruit, de flou et de readout de ce rapport.

## 10. Confrontation aux essais physiques (addendum de l'orchestrateur, 2026-12-02)

Cette campagne a tourné sur ai1 pendant que les deux premiers essais physiques avaient lieu :
elle n'a donc pas servi à les préparer, et les essais n'ont pas suivi la recommandation du §7
(ils ont utilisé l'écran A interne, HDR actif, téléphone tenu à la main). Elle sert maintenant
d'étalon du simulateur.

| Grandeur | Simulation (ce rapport) | Matériel réel | Écart |
|---|---|---|---|
| 1 Mio, B+H+V+D, écran A | 48,2 à 48,3 s (§6) | 68 à 88 s (`M3_physique_essai1.md`, durée non tracée) | le réel est 1,4 à 1,8 fois plus long |
| Paquets valides par voie, téléphone stable | couverture 0,94 à 1,00 (§4) | jusqu'à 100 % des tuiles validées sur les quatre voies (`M3_physique_essai2.md`) | cohérent |
| Captures de détail à cheval sur une transition | 25 à 38 % avec au moins une tuile mélangée (§5) | paliers à 1/3 des captures de détail, sans perte de symboles uniques (`research/lab/docs/RESONANCE.md`) | cohérent en ordre de grandeur |
| Phase écran/caméra figée sur l'écran A | prévue (§5) | observée : régimes stables, changements abrupts (cause candidate : rafraîchissements manqués par l'émetteur) | cohérent |

Lecture :

- L'essai 2 (4 Mio en 363 s) n'a pas d'équivalent dans cette campagne (1 Mio seulement) ; il
  comportait un arrêt forcé, une reprise et un changement de prise en main. Sa lenteur vient de
  l'ordre séquentiel du carrousel P0, que le simulateur reproduit quand on lui donne les pertes
  réelles (`M4_ordonnancement.md`), pas d'un défaut du modèle optique.
- L'écart sur 1 Mio (48 s simulées contre 68 à 88 s) va dans le même sens. Explication
  probable, non vérifiable pour l'essai 1 dont la trace était désactivée : avec 1 à 5 % de pertes
  bien réparties, le simulateur ne manque presque jamais un bloc au premier passage, alors qu'un
  téléphone tenu à la main en manque. Les durées simulées en P0 sont donc à lire comme des
  **bornes basses**.
- Les hypothèses à recaler restent celles du §9 (temps de lecture du capteur, bruit, réponse des
  pixels) : elles relèvent maintenant de l'Optical Lab (`research/lab/`), qui les mesure directement au
  lieu de les supposer.
