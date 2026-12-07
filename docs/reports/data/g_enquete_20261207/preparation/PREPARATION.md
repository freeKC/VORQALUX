# Enquête G, préparation : sources gelées, binaires Linux, équivalence avec les binaires de la séance

Écrit le 2026-12-07. Enquête POSTÉRIEURE aux mesures de la séance G du 2026-12-06 : elle ne change RIEN
au verdict de la séance (règle gelée, registre `registre_G.json` figé). Tout décodage fait ici est un
DIAGNOSTIC (décodage d'enquête sur capture réelle), jamais une « réparation » d'une prise.

Étiquettes : **MESURE** = décodage du registre déjà publié (sorties de la séance, binaires Windows
gelés) ; **DIAGNOSTIC** = décodage ou analyse d'enquête sur capture réelle ; **CALCUL** ; **HYPOTHÈSE** ;
**NOT RUN**.

Notations : `<enquete_G>` = dossier de travail de l'enquête sur la machine de calcul ;
`<données>` = bruts de la séance sur la machine de calcul (lecture seule) ; `<séance>` = dossier de séance d'origine.
Tous les chemins ci-dessous sont relatifs à `<enquete_G>` sauf mention contraire.

## 1. Résumé

- Sources du commit gelé `ec2a81c` (« Séance G : registre figé ») envoyées par `git archive`, sans
  aucune écriture dans le dépôt local ; binaires Linux release de `vorqalux` (sous-commande
  `fast-decode`) et de `ff1-labreplay` construits sur la machine de calcul avec **rustc 1.100.1
  (20ddd0171 2026-11-25)**, la même version que celle des binaires Windows gelés (vérifié dans les
  binaires eux-mêmes, § 3).
- Archive `seanceG_hors_bruts.tar` extraite.
- Équivalence (DIAGNOSTIC) sur GC-E1 et GC-E3, commandes de `decoder.sh` rejouées à l'identique :
  **GC-E3 : identique à l'octet** sur tout ce qui n'est ni une durée ni un chemin, `verdict.json`
  compris (code 4, **12 états en désaccord**, 14 blocs de différence en coset, GMI identiques sur
  toutes les décimales). **GC-E1 : identique** pour `codes.csv`, `types.csv`, `types_rejeu.csv`,
  les décompteurs, le code de retour (0) et les **0 état en désaccord** ; seules diffèrent, dans
  `verdict.json`, les GMI à pleine précision des deux types de 2 px (`c2:3`, `c2:2`) et les deux
  informations mutuelles globales, d'au plus 4,6 × 10⁻⁹ bit (dès la 9e décimale), plus une valeur
  par état arrondie à la 6e décimale. Cet écart est un fait d'enquête (§ 5).
- Sur Linux, `ff1-run` rend des sorties identiques à l'octet avec 1, 4 et 8 fils (DIAGNOSTIC) : l'écart
  de GC-E1 ne vient pas du nombre de fils côté Linux.

## 2. Ce qui est disponible sur la machine de calcul

| Chemin (relatif à `<enquete_G>`) | Contenu |
|---|---|
| `archives/ec2a81c.tar` | `git archive --format=tar ec2a81c` (commit `ec2a81c5796a050900a419ef71f7edd3cb4aa7f9`), 158 556 160 o, SHA-256 `5c772e3323564c2cbdc9b97dbf4fe29675cf0b2b80cfb08a4942ddff51d0cfba` (même empreinte des deux côtés après transfert) |
| `src/ec2a81c/` | sources extraites de cette archive ; un seul fichier ajouté par la construction : `crates/fast/labreplay/Cargo.lock` (comme lors du gel, § 3) |
| `target/release/vorqalux` | `vorqalux 0.1.0`, ELF x86-64, 33 467 552 o, SHA-256 `3ee0df6f934ae1e43d3c36de87cc7dbee87b4c5b90b2860340a3bf371021b020` |
| `target-labreplay/release/ff1-labreplay` | ELF x86-64, 28 333 712 o, SHA-256 `aa6179ab1e221d18bab7de7545c4f7d691ce26a5f7c170f2d1239c20a7e7a9a4` ; sonde `ff1-run --neighbor-eq` sans capture : « erreur : --capture, --file et --out exigés … » (option présente) |
| `cargo-home/` | CARGO_HOME de l'enquête : copie de l'index et du cache du registre hors ligne du laboratoire (aucun téléchargement n'a été nécessaire) |
| `hors_bruts/seanceG-20261206/` | archive `seanceG_hors_bruts.tar` extraite : `bin/` (les trois `.exe` gelés, SHA-256 relus : identiques au registre), `emissions/<émission>/` (journaux d'émission), `analyse/<émission>/` (`decoder.sh`, `bilan.json`, `recepteurs.json`, `tx_txlog.jsonl`, `rx/<prise>/…` = sorties locales de référence), `<prise>/` (dont `tx_log.jsonl`, `check.txt`, `emission_prise.json`), `gC_512k.bin`, `gA_12m.bin`, `registre_G.json`, `plan_G.tsv`, `gel-ec2a81c/` |
| `rejeu/E20261206-223329-GC/rx/GC-E1/`, `…/GC-E3/` | DIAGNOSTIC : `dec_eq/`, `ff1run_eq/`, journaux `.log` et durées `.time` des binaires Linux |
| `rejeu/E20261206-223329-GC/fils/GC-E1_ff1run_eq_j{8,4,1}/` | DIAGNOSTIC : `ff1-run` de GC-E1 avec 8, 4 et 1 fils |
| `comparaison/<prise>_<sortie>.json` | détail des comparaisons, fichier par fichier |
| `scripts/` | `env.sh`, `build_cli.sh`, `build_labreplay.sh`, `rejouer_prise.sh`, `rejouer_E1_E3.sh`, `fils_GC-E1.sh`, `comparer.py` |
| `journaux/` | journaux de construction et de rejeu, `labreplay_Cargo.lock` (copie du verrou produit) |

Bruts (hors `<enquete_G>`, lecture seule) : `<données>/<prise>/capture/s1_<prise>_<hhmmss>/luma.raw`
(et `frames.jsonl`, `meta.json`, `stats.json`). Contrôle fait (DIAGNOSTIC) : le SHA-256 de `luma.raw` de
GC-E1 (`84ad515a…590a0083`) et de GC-E3 (`5e3b04a2…5e99e9d`) est celui consigné au rapatriement
(`<prise>/offload.json`) ; `frames.jsonl`, `meta.json` et `stats.json` sont identiques à ceux de
l'archive ; `gC_512k.bin` a le SHA-256 attendu `f6b642de…a2ddd0`.

**Attention, données privées.** L'archive extraite contient des fichiers qui portent le numéro de série
du téléphone (`run.json`, `finish.json`, `pull.json`, `commands.log`, `session.env`, entre autres). Ils
restent sur la machine de calcul ; ne jamais les recopier dans un livrable.

Copies locales (hors dépôt) de ce lot : `scripts/` (mêmes scripts), `sorties/` (journaux, durées,
comparaisons, verrou de `ff1-labreplay`), chemins privés remplacés par `<enquete_G>`, `<données>`, `<séance>` ;
dans les deux `dec_eq.log`, le caractère U+2014 écrit par l'outil est remplacé par un trait d'union
(les originaux, intacts, restent sur la machine de calcul).

## 3. Construction

Chaîne Rust : celle déjà présente sur la machine de calcul (`rustup` et
`cargo/bin`, utilisés en lecture), **rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1 (3acc79c0c
2026-11-05)**, cible `x86_64-unknown-linux-gnu`. Les binaires Windows gelés (`vorqalux.exe`,
`ff1-labreplay.exe`) portent dans leurs chemins de bibliothèque standard le commit
`rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf` : **même version de Rust** (cible Windows
`x86_64-pc-windows-msvc`). Les empreintes des binaires ne peuvent pas se comparer d'une cible à l'autre.

Environnement (`scripts/env.sh`) : `RUSTUP_HOME` et `PATH` vers la chaîne partagée ;
`CARGO_HOME=<enquete_G>/cargo-home` ; `CARGO_TARGET_DIR=<enquete_G>/target`.

| Binaire | Commande (depuis `src/ec2a81c`) | Résultat |
|---|---|---|
| `vorqalux` | `cargo build --release --offline --locked -j 8 -p vorqalux` (verrou du commit) | code 0, 31,8 s |
| `ff1-labreplay` | `CARGO_TARGET_DIR=<enquete_G>/target-labreplay cargo build --release --offline -j 8 --manifest-path crates/fast/labreplay/Cargo.toml` | code 0, 28,2 s |

`ff1-labreplay` est hors du workspace et n'a pas de `Cargo.lock` suivi : il a été construit comme au
gel (`G_seance_mode_emploi.md` § 1 (b) : résolution hors ligne sans verrou préalable). Contrôle
(CALCUL) : les 47 crates externes du verrou produit (SHA-256 `dfccc29b…7129c6`) ont toutes la même
version que dans le `Cargo.lock` du workspace et dans `lab/Cargo.lock` du commit (quand elles y
figurent) ; les 12 versions de crates lisibles dans `ff1-labreplay.exe` gelé (`crossbeam-deque` 0.8.8,
`crossbeam-epoch` 0.9.21, `ppv-lite86` 0.2.21, `rand_chacha` 0.10.0, `raptorq` 2.0.2, `rayon` 1.12.0,
`rayon-core` 1.13.0, `serde` et `serde_core` 1.0.229, `serde_json` 1.0.154, `tinyvec` 1.13.3,
`unicode-normalization` 0.1.26) sont celles du verrou produit ; même contrôle pour `vorqalux.exe` :
ses 19 versions lisibles (les 12 ci-dessus, plus `anstyle` 1.0.14, `clap_builder` 4.5.42, `clap_lex`
0.7.7, `fdeflate` 0.3.7, `flate2` 1.1.11, `miniz_oxide` 0.9.1, `png` 0.18.1) figurent dans le
`Cargo.lock` du commit, que la construction `--locked` suit.

## 4. Rejouer une prise

Commande type (sur la machine de calcul) :

```sh
<enquete_G>/scripts/rejouer_prise.sh <émission> <prise> <SHA-256 attendu> <fichier émis> [dossier de sortie]
# exemples
<enquete_G>/scripts/rejouer_prise.sh E20261206-223329-GC GC-E3 f6b642dee9eacee28887c0101c275a5f9792c7eae3c487f557559742b6a2ddd0 gC_512k.bin
<enquete_G>/scripts/rejouer_prise.sh E20261206-231249-GA GA-E3 fb46d22b627d02ff23506c4d6b5a8bcd5ad8faaa8da5fa54ef33da72e900b287 gA_12m.bin
```

Le script se place dans le dossier de sortie (par défaut `rejeu/<émission>`) et lance, avec
`RAYON_NUM_THREADS=8`, exactement les deux commandes de `decoder.sh` (chemins seuls remplacés) :

```sh
vorqalux fast-decode --capture <données>/<prise>/capture/s1_<prise>_<hhmmss> --expect-sha256 <SHA> --neighbor-eq --out rx/<prise>/dec_eq --force
ff1-labreplay ff1-run --capture <idem> --file hors_bruts/seanceG-20261206/<fichier émis> --txlog hors_bruts/seanceG-20261206/<prise>/tx_log.jsonl --out rx/<prise>/ff1run_eq --neighbor-eq --codes affiche --fast-decode rx/<prise>/dec_eq/rapport
```

Pour un décodage avec d'autres options (DIAGNOSTIC), passer un AUTRE dossier de sortie et l'étiqueter ;
ne jamais écrire dans `rejeu/<émission>/rx/` ni dans `hors_bruts/`. Comparer à la référence :
`python3 -I scripts/comparer.py hors_bruts/seanceG-20261206/analyse/<émission>/rx/<prise>/<sortie> <rejeu>/rx/<prise>/<sortie> [comparaison.json]`.

## 5. Équivalence avec les binaires Windows gelés (DIAGNOSTIC)

Référence = sorties de la séance dans `hors_bruts/seanceG-20261206/analyse/E20261206-223329-GC/rx/<prise>/`
(MESURE, binaires gelés, Windows, 32 fils). Rejeu = binaires Linux ci-dessus, 8 fils, mêmes commandes.

### 5.1 Tableau d'équivalence

| Pièce | GC-E1 | GC-E3 |
|---|---|---|
| `fast-decode --neighbor-eq` : code, statut | 0, PASS / 0, PASS | 0, PASS / 0, PASS |
| `dec_eq/rapport/codes.csv` | **identique à l'octet** | **identique à l'octet** |
| `dec_eq/rapport/types.csv` | **identique à l'octet** | **identique à l'octet** |
| `progression.csv` ; fichier reconstruit, `manifest.bin`, `commits.log` | identiques à l'octet | identiques à l'octet |
| `etats.csv`, `images.csv` | seules diffèrent les colonnes de durée (`*_ms`) | idem |
| `summary.json` | diffèrent seulement : chemins (`capture`, `final_path`, `report_dir`), `peak_rss_bytes`, 34 clés `timing.*` (dont `timing.threads` 32 / 8) | idem |
| `summary.txt`, `reprise.json` | chemins, durées, mémoire, nombre de fils | idem |
| `ff1-run --neighbor-eq` : code de retour | 0 / 0 | **4 / 4** |
| `verdict.json` | diffère seulement par 8 valeurs flottantes (ci-dessous) | **identique à l'octet** |
| États en désaccord (`agreement.states_disagree`) | **0 / 0** | **12 / 12** |
| Blocs de différence en coset ; `real_block_diff` ; étalonnages ; charges fausses | 0 ; 0 ; 0 ; 0 des deux côtés | 14 ; 0 ; 0 ; 0 des deux côtés |
| Comparaison au rapport `--fast-decode` (identiques / comparés) | 382 / 382 des deux côtés | 1 161 / 1 161 des deux côtés |
| `types_rejeu.csv` (GMI à 6 décimales) | **identique à l'octet** | **identique à l'octet** |
| `gmi.csv`, `observations.csv`, `state_obs.csv`, `state_codes.csv`, `produit_rejeu.csv`, `reference.csv`, `suite_blocs.csv`, `zones.csv`, `zones_etats.csv`, `analyse/conditions.csv` | identiques à l'octet | identiques à l'octet |
| `states.csv` | 1 ligne sur 382 : état 337246666 (`c2:2`), `mi_etat_bits` 0,867542 / 0,867541 | identique à l'octet |
| `blocks.csv`, `ff1_blocks.csv`, `frames.csv`, `summary.txt` | seules diffèrent les durées (`decode_ms`, `total_ms`, `front_ms`, lignes de coûts) et le nombre de fils | idem |

GMI par type de `verdict.json`, pleine précision (référence Windows / rejeu Linux ; écart Linux moins
Windows) :

| Prise, type | `gmi_bits` (avec égaliseur) | `gmi_sans_egaliseur_bits` | `gmi_cellules_codees_bits` |
|---|---|---|---|
| GC-E1 `c2:3` | 0.923237389508049 / 0.9232373908622589 (+1,35e-9) | 0.7922239445282153 / 0.7922239436600271 (−8,68e-10) | 0.9232420705848646 / 0.9232420719471224 (+1,36e-9) |
| GC-E1 `c2:2` | 0.923683279832301 / 0.9236832785474163 (−1,28e-9) | 0.7910607792847996 / 0.791060783908565 (+4,62e-9) | 0.9236678659907872 / 0.9236678646855199 (−1,31e-9) |
| GC-E1 `c4:3` | 0.9988117908642821, identique | 0.9985577301670098, identique | 0.9988098537417233, identique |
| GC-E1 `c8:0` | 0.9991968044130509, identique | 0.9990653582405552, identique | 0.999195350731864, identique |
| GC-E3, les quatre types | identiques sur toutes les décimales (`c2:3` 0.644610564587899, `c2:2` 0.6344027781130224, `c4:3` 0.9984713364520863, `c8:0` 0.9991258282655744) | identiques | identiques |

GC-E1, informations mutuelles globales : `mi_obs_bits` 0.8142496764632742 / 0.8142496756203922
(−8,4e-10) ; `mi_state_bits` 0.9307174201357176 / 0.9307174204041181 (+2,7e-10). Décomptes de blocs
(produit, rejeu réel, rejeu en coset) identiques pour les quatre types des deux prises (GC-E3 `c2:2` :
produit 8 320, coset 8 306 des deux côtés).

### 5.2 Ce que l'écart de GC-E1 dit, et ne dit pas

- **Fait (DIAGNOSTIC).** Sur GC-E3, la chaîne Linux reproduit à l'octet le rejeu de la séance, y compris
  les 12 états en désaccord entre le rejeu en coset et le produit : **ce désaccord est déterministe et
  ne dépend ni de la plateforme (Windows MSVC / Linux GNU) ni du nombre de fils (32 / 8)** pour cette
  prise. Une explication du type « bruit flottant propre à Windows » est donc écartée pour GC-E3 ;
  l'enquête sur le coset peut travailler sur la machine de calcul avec ces binaires.
- **Fait (DIAGNOSTIC).** Sur GC-E1, l'écart est confiné aux grandeurs flottantes de l'outil de rejeu
  (GMI des types de 2 px, informations mutuelles), à au plus 4,6 × 10⁻⁹ bit ; aucun décompte, aucun
  code de retour, aucune admission ne change (R / GMI de `c2:3` : 0,722 des deux côtés, écart de
  l'ordre de 10⁻⁹). Le produit (`fast-decode`) est identique, durées mises à part.
- **Fait (DIAGNOSTIC).** `ff1-run` Linux avec 1, 4 et 8 fils (`fils/`) : `verdict.json`,
  `types_rejeu.csv`, `states.csv`, `gmi.csv`, `observations.csv`, `state_obs.csv`, `produit_rejeu.csv`,
  `zones_etats.csv` identiques à l'octet. Le binaire Linux ne dépend pas du nombre de fils.
- **Lecture du code (CALCUL sur les sources gelées).** `mi_obs_bits` vient d'un histogramme à comptes
  ENTIERS des valeurs souples du front (`MiHistogram`, 64 cases, `ff1run.rs` l. 995 à 1036), puis d'une
  somme fixe de 128 termes : un écart de 8 × 10⁻¹⁰ demande que des comptes changent, donc que des
  valeurs souples (f32) d'au moins quelques cellules diffèrent entre Windows et Linux sur GC-E1 ; un
  écart d'un ulp sur `log2` ne donnerait qu'environ 10⁻¹⁶. `c4:3` et `c8:0` n'étant pas touchés,
  l'écart reste dans la grille de 2 px, qui partage étalonnage et égaliseur d'état en état.
- **HYPOTHÈSES, par vraisemblance.** (1) Fonctions transcendantes de la bibliothèque mathématique du
  système (UCRT sous Windows, glibc sous Linux) dans le front géométrique (`vq-phy` : détection,
  homographie ; `vq-fast` : `hypot`, mélange), qui rendent un ulp de différence pour quelques entrées et
  déplacent quelques échantillons d'une case ; l'écart se propage ensuite aux états de 2 px suivants par
  l'étalonnage et l'égaliseur adaptatifs. (2) Différence de génération de code entre les deux cibles
  (même rustc, conventions et bibliothèques différentes). (3) Dépendance au nombre de fils du SEUL
  binaire Windows (32 fils), que le contrôle Linux ne peut pas exclure. Pourquoi GC-E3 n'est pas touché
  et GC-E1 l'est : non établi (chemin propre aux images 3840 × 2160 ?).
- **Expériences qui trancheraient.** (a) `ff1-labreplay.exe` gelé sur GC-E1 avec `RAYON_NUM_THREADS=8`
  (et 1) sur un poste Windows : identique à la sortie Windows 32 fils, l'hypothèse (3) tombe ; identique
  à Linux, elle est établie. NOT RUN (poste local exclu des calculs lourds dans ce lot). (b) Vidage des
  valeurs souples par cellule et par image sur les deux plateformes, pour localiser la première image
  qui diffère et la fonction en cause (1 contre 2). NOT RUN (demande une option de vidage, donc un
  binaire modifié, hors du gel). (c) Même comparaison sur les autres prises 3840 × 2160 (GA-E1) et
  2560 × 1440 (GC-E2). NOT RUN.

Conséquence pour l'enquête : les binaires Linux sont **équivalents aux binaires gelés** pour tout ce
que le verdict lit (statuts, `codes.csv`, `types.csv`, décomptes, codes de retour, états en désaccord,
GMI à 6 décimales de `types_rejeu.csv`) sur ces deux prises ; à pleine précision, ils sont identiques
sur GC-E3 et diffèrent de quelques 10⁻⁹ sur GC-E1. Les autres prises n'ont pas été comparées (NOT RUN).

## 6. Durées mesurées

Machine de calcul partagée (charge moyenne de 2 à 4 pendant les rejeux) : durées murales indicatives.
Windows = durées écrites par les binaires gelés dans les sorties de la séance (poste local, 32 fils).

| Étape | Linux, 8 fils (DIAGNOSTIC) | Windows gelé (séance) |
|---|---|---|
| Envoi des sources `ec2a81c` (archive, transfert, contrôle, extraction) | 6 s | sans objet |
| Construction `vorqalux` release | 31,8 s | non consignée |
| Construction `ff1-labreplay` release | 28,2 s | non consignée |
| GC-E1 `fast-decode --neighbor-eq` (572 images 3840 × 2160) | 26,2 s ; pic résident 105,5 Mio | 15,8 s ; 102,9 Mio |
| GC-E1 `ff1-run --neighbor-eq` | 128,6 s ; pic 1,07 Gio | 103,5 s |
| GC-E3 `fast-decode --neighbor-eq` (1 742 images 1920 × 1080) | 94,0 s ; pic 100,2 Mio | 62,5 s ; 94,4 Mio |
| GC-E3 `ff1-run --neighbor-eq` | 462,1 s ; pic 2,37 Gio | 355,3 s |
| GC-E1 `ff1-run`, 8 / 4 / 1 fils (contrôle) | 128,8 s / 130,4 s / 174,5 s | sans objet |

Rejeu complet d'une prise (les deux commandes) : environ 2,6 min pour GC-E1, 9,3 min pour GC-E3.
Mémoire : moins de 2,5 Gio par prise de 1 742 images ; deux prises peuvent tourner ensemble sur la
machine de calcul, chacune limitée à 4 fils, sans dépasser 8 fils au total.

## 7. Limites de ce lot

- Équivalence vérifiée sur deux prises seulement (GC-E1, GC-E3) et pour les seules commandes
  `--neighbor-eq` ; `dec/`, `dec_xd/`, `ff1run/` et les autres prises : NOT RUN.
- La cause de l'écart flottant de GC-E1 n'est pas établie (§ 5.2).
- Aucun processus ne tourne plus sur la machine de calcul à la fin de ce lot ; rien n'a été écrit hors
  de `<enquete_G>` ; rien n'a été écrit dans le dépôt local.
