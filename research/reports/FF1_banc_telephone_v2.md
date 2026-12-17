# Banc FF1 du téléphone, version 2 : égaliseur à voisinage, tenue soutenue, reprise (2026-12-05)

Outil : `research/tools/ff1_bench_phone.sh` (sous-commandes `prepare`, `verifier`, `run`, `soutenu`,
`rapatrier`). Suite du banc du matin (`FF1_L8_banc_S24.md`) et du § 8.2 du lot L8c
(`FF1_L8c_egaliseur.md`). **Rien n'a tourné sur le téléphone** (pas branché) : tout résultat sur
l'appareil est **NOT RUN** ; les durées de connexion ci-dessous sont des **CALCULS** ; seuls la
préparation et les essais contre le faux adb sont des **TEST** sur ce PC.

## 1. Ce qui change

| Besoin | Réponse |
|---|---|
| Coût de l'égaliseur sur l'appareil (L8c § 5.4 : NOT RUN) | `prepare --neighbor-eq` et `run --neighbor-eq` (§ 3) |
| Tenue dans la durée (scripts ad hoc `soutenu.sh`, `soutenu2.sh` du matin) | sous-commande `soutenu` (§ 4) |
| Chauffe de la charge USB (réserve du matin) | relevé « branché ou non » à chaque relevé ; `soutenu --detache` puis `rapatrier` (§ 4.3) |
| Dossier resté sur le téléphone ce matin (`pkill -f`) | piège de sortie (signaux suivants ignorés), `pkill` par nom, suppression à part, vérification (§ 5) |
| Liaison coupée, Ctrl-C, arrêt forcé | rapatriement repris (`rapatrier`), code 5 si le nettoyage n'est pas vérifié (§ 5) |
| Banc précédent encore sur le téléphone | refus (code 3, rien poussé) ; `rapatrier` d'abord, y compris un reliquat de provenance inconnue (§ 5) |
| Préparation périmée | refus (code 3) si l'empreinte des sources du dépôt a changé ou si un binaire ne correspond plus au manifeste (§ 2) |

Le binaire embarqué (`crates/fast/devbench`) n'a pas changé : il rend déjà les fréquences
maximales permises, la mémoire et l'état de l'option (`parametres.egaliseur_voisinage`).
`research/reports/data/ff1_L8_banc_S24/tableau.py` lit les nouvelles sorties (colonne « Égaliseur »,
synthèse par réglage, tableau des relevés) et redonne à l'identique le `tableau.md` du matin.

## 2. Préparation (TEST, faite)

`D:/dev/VORQALUX/work/ff1/banc_v2/prep` (journal `../prepare.log`, 114 s), refaite sur le commit
`579fd34` (sources `89ea2d20dcc665fa`, les mêmes que celles du commit `4f4b1e8`), puis rejouée
après les corrections du § 9 avec le nouveau `prepare` (journal `../prepare_correcteur.log`,
108 s, code 0, contrôle de l'empreinte portée par les deux binaires : OK) : manifeste identique
octet pour octet, mêmes empreintes de référence :

- binaire Android : ELF de type DYN, PIE (FLAGS_1 PIE, interpréteur `/system/bin/linker64`),
  trois segments LOAD alignés sur 0x4000 (16 Kio), aucune TEXTREL, aucun segment TLS,
  dépendances `libc.so`, `libm.so`, `libdl.so` seulement, **aucune importation réseau** ;
  3 396 240 octets dépouillé, SHA-256 `9af1101a…` (manifeste) ;
- extrait F-r3, images 300..326 de `s1_F-r3_143150` (26 images, 215 654 400 octets) ;
  `meta.json` et `frames.jsonl` ont les mêmes empreintes que l'extrait du matin. Le `luma.raw` du
  jeu ayant été déplacé sur E: (voir `luma.raw.DEPLACE.txt` dans le jeu), il est lu par une vue
  `work/ff1/banc_v2/source_vue/s1_F-r3_143150` (copie de `meta.json` et `frames.jsonl`, lien
  symbolique vers le `luma.raw` déplacé ; rien n'est écrit dans le jeu) ;
- référence PC `stages --repeat 3 --neighbor-eq les-deux,oui:f32,oui:k2` : 8 réglages, 17 états
  et 1 003 blocs sur 1 003 pour chacun, **même empreinte de décodage `5062269c0c5cacaf` pour les
  huit** (celle du matin) ; empreintes des blocs : `complet` 34d8e516, `complet_egal` et
  `complet_egal_f32` ef844964, `complet_egal_k2` 9619bcca, `suivi_n2` cb677edb, `suivi_n2_egal`
  et `suivi_n2_egal_f32` d495423d, `suivi_n2_egal_k2` baf219a1 ; empreintes LDPC à 16 et 32
  blocs ; `realtime` ×1 du PC sans et avec l'option (pour information).

Conséquence pour le critère d'identité : sur cet extrait, tous les réglages décodent tous les
blocs, l'empreinte de décodage ne distingue pas l'égaliseur. **L'identité arm64 de l'égaliseur
est donc jugée au bit** (empreintes des blocs et des états, itérations comprises) ; le matin, la
chaîne sans l'option était déjà identique au bit au PC sur les quatre classes (`run1/compare`).

`run` et `soutenu` recalculent l'empreinte des sources (récepteur, banc, `Cargo.lock`) et
refusent (code 3) une préparation dont l'empreinte diffère ou dont un binaire (Android, et
Windows pour `run`) ne correspond plus au manifeste. `prepare` vérifie en outre que les DEUX
binaires portent l'empreinte des sources du dépôt (`VQ_BENCH_SOURCES`, inscrite à la
compilation) : un `--no-build` sur un répertoire cible compilé depuis un autre arbre échoue.
`verifier --neighbor-eq` fait ces contrôles sans téléphone.

## 3. `run --neighbor-eq` : ce que mesure chaque étape

| Étape | Mesure | Réglages |
|---|---|---|
| info | classes de cœurs, fréquences, mémoire | - |
| realtime x1, x1_d6, x1_f3 (15 s) | tenue à ×1, à froid, sans l'option (comme le matin) | 2 fronts ; allocation D6 ; 3 fronts |
| realtime x1_f3_egal, x1_f4_egal (15 s) | **tenue à ×1 avec l'égaliseur**, occupation du fil d'étalonnage | 3 et 4 fronts |
| stages c0, c1, c2 | coût par étage d'un fil épinglé, sans et avec l'option ; dont égaliseur | `les-deux` (4 réglages) |
| stages c3 (classe la plus rapide) | idem, plus les variantes moins chères | `les-deux,oui:f32,oui:k2` (8 réglages) |
| ldpc par classe, ingest c0 et c3 | comme le matin | - |
| comparaison au PC | décodage de chaque réglage ; **identité au bit des réglages `_egal`** ; empreintes LDPC | - |

Le résumé (`resume.txt`) donne pour chaque passe realtime l'état de l'option, l'étalonnage p50 /
p95 et l'occupation du fil `vq-ff1-etalonnage`, et pour chaque réglage de `stages` la part
« dont égaliseur à voisinage ». Codes : 0 complet et identique ; 4 si un réglage `_egal` n'est pas
identique au bit au PC, si un décodage diffère, ou si `stages` n'est pas reproductible entre
répétitions (prioritaire sur 1) ; 1 étape en échec ; 5 nettoyage non vérifié ; 6 délai global
(420 s avec l'option) atteint ; 7 épinglage non effectif ; 9 numéro de série retrouvé.

## 4. `soutenu`

### 4.1 Plan par défaut

Passes `realtime` de 60 s enchaînées à cadence nominale (×1) par un script poussé sur le
téléphone : 4 passes à 2 fronts, 4 à 3, 4 à 4, puis 4 à 4 fronts **avec l'égaliseur** (`--plan
2:4,3:4,4:4,4e:4`) ; puis balayage de 20 s aux vitesses ×1,25, ×1,5 et ×2 pour 2, 3 et 4 fronts,
chacune sans puis avec l'option (`--balayage 1.25,1.5,2 --balayage-fils 2,3,4`) : 34 passes,
étiquettes `s01_f2` … `s16_f4_egal`, `b17_v1.25_f2` … `b34_v2_f4_egal`. `--minutes M` borne le
plan (passes au-delà listées NOT RUN, code 6) ; `--passe-s`, `--balayage-s`, `--releve-s`
règlent les durées.

### 4.2 Relevés

Avant le plan, toutes les 30 s pendant chaque passe, à la fin de chaque passe et à la fin :
heure murale, `dumpsys battery`
restreint aux lignes `AC/USB/Wireless/Dock powered`, `status`, `level`, `temperature`,
`voltage`, `current now`, `Charge counter` (sans les lignes d'historique
`ACTION_BATTERY_CHANGED`), `dumpsys thermalservice` (état thermique, températures SKIN, BAT, AP
des sections « Cached » et « Current temperatures from HAL » ; le tableau retient la seconde et
marque « (cache) » une valeur qui ne vient que de la première), `VmRSS`, `VmHWM`, `Threads` du
processus du banc, et pour chaque groupe de cœurs (`/sys/devices/system/cpu/cpufreq/policy*`)
les cœurs, la fréquence courante, la maximale permise et la nominale. Le tableau final
(`tableau.md` du dossier de sortie, par `tableau.py`) donne les passes (avec la colonne « Hors
rejeu », ci-dessous), une synthèse par (vitesse, fronts, égaliseur) et les relevés avec la
colonne « Alimentation » (USB, secteur, sans fil, ou « non »).

**Mise en veille.** Par passe : durée murale (`mur_s` d'`avancement.txt`, par `date`, horloge
qui continue pendant la veille) moins durée mesurée par le binaire (`replay_wall_s` + vidange +
amorçage, par `Instant` de Rust, soit `CLOCK_MONOTONIC`, arrêtée pendant la veille). Le coût
normal (chargement de l'extrait, écriture) est de 1 à 2 s, ± 1 s d'arrondi de `date +%s` ; au-delà
de 5 s la passe est marquée « VEILLE ? ». `/proc/uptime` ne convient pas : il suit
`CLOCK_BOOTTIME`, qui compte la veille (la première version de ce banc s'y fiait, à tort, § 9).
Limite : une veille entre deux passes (≈ 2 s sans binaire) n'est pas vue, une veille pendant
une passe l'est.

### 4.3 Variante détachée (sans la chauffe de la charge USB)

`soutenu --detache` pousse tout, lance le script du téléphone par `setsid nohup` (aucun réglage
du téléphone) et rend la main (code 10). On peut alors débrancher le câble ; le script enchaîne
les passes, relève l'alimentation à chaque relevé, puis efface lui-même le binaire et l'extrait
(il ne reste sur le téléphone que ses sorties, quelques Mio, sous `/data/local/tmp/vqbench`).
Après rebranchement, `rapatrier --out <même dossier>` attend la fin du plan, rapatrie, nettoie,
vérifie et fait le tableau. Faisabilité **NOT RUN** sur l'appareil : (a) que le processus lancé
par `adb shell` survive au débranchement (attendu avec `setsid nohup`, essayé seulement sur le
faux téléphone) ; (b) que le téléphone ne se mette pas en veille écran éteint : le banc ne peut
pas l'empêcher sans réglage (ni `svc power stayon`, ni paramètre d'écran) ; **garder l'écran
allumé à la main** (le toucher de temps en temps) et lire la colonne « Hors rejeu » : une passe
marquée « VEILLE ? » est sans valeur pour la tenue.

Tant que le détaché n'est pas rapatrié, `run` et `soutenu` refusent de démarrer (code 3, rien
poussé) et désignent le dossier à donner à `rapatrier`.

## 5. Robustesse

- **Banc précédent** : avant tout envoi, `run` et `soutenu` regardent si
  `/data/local/tmp/vqbench` existe ; si oui, **refus (code 3), rien n'est touché**, avec le
  dossier de sortie d'origine (noté sur le téléphone dans `origine.txt` à l'envoi) et la commande
  `rapatrier --out` à lancer. Un reliquat sans `origine.txt` se rapatrie vers un dossier NEUF
  (`rapatrier --out <dossier neuf>` : mode « reliquat » : arrêt, rapatriement, suppression
  vérifiée).
- **Piège** sur EXIT, INT, TERM et HUP, armé dès le début : à une sortie anticipée, les
  signaux suivants sont **ignorés** (un second Ctrl-C ou le TERM d'un outil ne coupe plus le
  nettoyage), puis, dans cet ordre : **arrêt** (fichier `STOP` lu par le script du téléphone
  avant chaque passe, script arrêté par son numéro **vérifié** par sa date de départ, champ 22
  de `/proc/PID/stat`, `pkill vq_fast_bench` par nom, jamais `-f`, seconde passe après 2 s),
  **rapatriement borné** à 60 s (`VQB_PULL_MAX_S`), `rm -rf /data/local/tmp/vqbench` dans une
  commande séparée, **vérification** de l'absence du dossier, du processus du banc et du script.
  Interruption : code 130 si le nettoyage est vérifié, 5 sinon. Le journal se termine toujours
  par `== FIN DU BANC : code N` ; son absence signale un arrêt sans piège (SIGKILL, arrêt forcé
  de l'arbre de processus sous Windows) : alors `rapatrier --out` du même dossier.
- **Liaison coupée** : étapes suivantes NOT RUN, nettoyage tenté, échec signalé par le **code 5**
  avec la commande de reprise. `rapatrier --out DOSSIER` reprend : fichiers déjà présents avec
  la même taille non repris, puis nettoyage vérifié et synthèse (`run` : comparaison au PC ;
  `soutenu` : tableau). L'état de reprise est dans `etat_banc.txt`.
- **Rapatriement** : un seul `adb pull /data/local/tmp/vqbench/out/.` vers un dossier d'attente
  (comme les scripts du matin : 28 fichiers en 0,1 s), puis contrôle de chaque fichier contre la
  liste du téléphone (taille) ; ce qui manque est repris un par un (`.part` jusqu'à vérification).
- **Dossier de sortie** : neuf ou vide exigé (code 64 sinon), pour ne jamais mêler deux bancs.
- **Numéro de série** : gardé en mémoire, jamais affiché ; toute sortie d'adb est filtrée
  (valeur littérale et adresses réseau masquées) ; recherche dans le dossier de sortie à la fin
  (code 9).
- **`--dry-run`** : toutes les commandes adb sont affichées, aucune n'est lancée (classes de
  cœurs hypothétiques c0 à c3) ; `run` et `soutenu` écrivent dans un dossier suffixé `-dry-run`,
  `rapatrier --dry-run` n'écrit rien (journal sur la console seulement).

## 6. Validation (TEST sur ce PC, refaite entièrement après les corrections du § 9)

- `bash -n` des trois scripts : correct ; `tableau.py` compile ; `rustfmt --check` du crate :
  correct (aucun code Rust touché, ni clippy ni `cargo test` relancés).
- `crates/fast/devbench/tests/bench_phone_test.sh` contre le faux adb (`fake_adb.sh` : faux
  `/sys` à deux groupes de cœurs, faux `dumpsys` avec lignes d'historique, `pidof` et `pkill` par
  nom, `pkill -f` refusé, coupure de liaison simulée, rapatriement ralenti à volonté,
  alimentation USB ou débranchée) : **50 vérifications réussies sur 50** (journal
  `work/ff1/banc_v2/test_correcteur.log`) : dry-run de `run` et `soutenu` sans aucun appel à
  adb, borne `--minutes`, préparation périmée refusée (code 3, rien poussé), binaire Windows
  différent du manifeste refusé, dossier de sortie non vide refusé, `run --neighbor-eq` nominal
  (6 réglages `_egal` identiques au bit au PC, code 0, rapatriement en un appel, ligne finale),
  référence altérée au bit (code 4, réglage désigné), étape en échec (code 1, téléphone
  nettoyé), coupure au milieu de `run` (code 5 ; `rapatrier --dry-run` sans appel ni écriture ;
  puis `rapatrier` : code 1, téléphone nettoyé), `soutenu` nominal (relevés sans historique,
  tableau, « Hors rejeu » de 1 à 2 s), veille simulée (seule la passe allongée est marquée),
  `soutenu` interrompu par deux TERM (130, nettoyé, passe 1 rapatriée, script arrêté par son
  numéro vérifié), coupure pendant `soutenu` (5, puis `rapatrier` : 0), `soutenu --detache`
  débranché (10 ; `run` lancé pendant le détaché : refus code 3, rien poussé) puis rapatrié (0,
  relevés « non » dans le tableau), reliquat (refus de `run`, puis `rapatrier` vers un dossier
  neuf : 0, nettoyé), numéro de série absent de toutes les sorties.
- `tableau.py` sans argument : `tableau.md` du matin redonné octet pour octet.
- Sur la vraie préparation : `verifier --neighbor-eq` : 0 ; `run --dry-run --neighbor-eq`,
  `soutenu --dry-run` (23 min 53 s annoncées), `soutenu --dry-run --detache --plan 4:4,4e:4
  --balayage aucun` et `rapatrier --dry-run` : code 0 (`work/ff1/banc_v2/dry/`) ; le dossier
  donné à `rapatrier --dry-run` est resté intact.

## 7. Pour l'orchestrateur : commandes, dans l'ordre (téléphone branché par USB, écran allumé)

Depuis la racine du dépôt (`source tools/env.sh` est fait par le script). Durées de connexion
CALCULÉES à partir du banc du matin (`run1/json` : realtime 16 à 17 s par étape, stages 31 s sur
c0 pour 2 réglages, 11 s sur c1 et c2 et 7 s sur c3 pour 2 réglages × 2 répétitions ; envoi
≈ 7 s ; passes du soutenu : 61,2 s par passe de 60 s, 21,4 s par passe de 20 s ; rapatriement en
un appel : 28 fichiers en 0,1 s).

**Lancer les commandes 1 et 3 EN ARRIÈRE-PLAN** (outil Bash avec `run_in_background: true`, puis
attendre la notification de fin, sans sonder) : leur pire cas dépasse la limite de 10 min d'une
commande au premier plan, et un arrêt forcé de l'arbre de processus sous Windows ne passe pas par
le piège : le banc continuerait sur le téléphone et son dossier y resterait.

| # | Commande | Connexion (CALCUL) |
|---|---|---|
| 0 | `research/tools/ff1_bench_phone.sh verifier --neighbor-eq` (sans téléphone ; attendu : code 0) | aucune |
| 1 | `research/tools/ff1_bench_phone.sh run --neighbor-eq --out D:/dev/VORQALUX/work/ff1/banc_v2/mesures/run_egal` (arrière-plan) | ≈ 4 min 25 s (contrôles 3 s, envoi 7 s, info 2 s, 5 realtime ≈ 83 s, stages ≈ 134 s : c0 ≈ 62, c1 et c2 ≈ 22 chacune, c3 ≈ 28, ldpc 16 s, ingest 6 s, rapatriement et nettoyage ≈ 10 s) ; jusqu'à ≈ 5 min 35 s si le bridage double le front pendant `stages` ; borne : délai global 420 s + une étape (≤ 180 s) + ≈ 20 s ≈ 10 min 20 s |
| 2 | pause, téléphone au repos, jusqu'à l'état thermique 0 (≈ 10 min ; le relevé « avant » de l'étape 3 le dira) | - |
| 3 | `research/tools/ff1_bench_phone.sh soutenu --out D:/dev/VORQALUX/work/ff1/banc_v2/mesures/soutenu_usb` (arrière-plan) | 23 min 53 s annoncées (16 × 62 s + 18 × 22 s + 45 s) ; jusqu'à 24 min 48 s si le rapatriement en un appel échoue (reprise fichier par fichier) ; borne de l'attente : annonce + 5 min |
| 4 (facultatif) | pause comme en 2, puis `research/tools/ff1_bench_phone.sh soutenu --detache --plan 4:4,4e:4 --balayage aucun --out D:/dev/VORQALUX/work/ff1/banc_v2/mesures/soutenu_batterie` (code 10 attendu) ; débrancher, garder l'écran allumé pendant le plan (8 × 62 s = 8 min 16 s, heure de fin annoncée dans la sortie), rebrancher | ≈ 20 s au lancement (contrôles, envoi 7 s, attente 3 s) |
| 5 (après 4) | `research/tools/ff1_bench_phone.sh rapatrier --out D:/dev/VORQALUX/work/ff1/banc_v2/mesures/soutenu_batterie` | ≈ 30 s si le plan est fini (interrogation, un rapatriement, nettoyage, tableau) ; sinon attente de la fin, au plus fin annoncée + 10 min |

Codes et reprises :

- **3 avec « REFUS : un banc précédent est sur le téléphone »** : rien n'a été poussé ; lancer la
  commande `rapatrier --out …` affichée (dossier d'origine), ou, si aucun dossier n'est indiqué
  (reliquat sans `origine.txt`), `research/tools/ff1_bench_phone.sh rapatrier --out
  D:/dev/VORQALUX/work/ff1/banc_v2/mesures/reliquat` (dossier neuf ; ≈ 30 s), puis relancer.
- **5** (liaison perdue, nettoyage non vérifié) : rebrancher puis `rapatrier --out` du même
  dossier.
- **Commande arrêtée de force** (le `journal.txt` du dossier de sortie ne finit pas par
  `== FIN DU BANC : code N`) : `rapatrier --out` du même dossier (attend la fin d'un soutenu,
  rapatrie, nettoie, vérifie).
- **6** de `run` : relancer avec `--quick` ou accepter le partiel. **4** de `run` : lire la ligne
  « identité arm64 de l'égaliseur » de `resume.txt` et les `compare/*.txt`.
- `rapatrier --dry-run --out …` montre ce qui serait fait sans rien lancer ni écrire.

À lire ensuite : `run_egal/resume.txt` (étalonnage et occupation avec l'option à froid ; part de
l'égaliseur par classe ; variantes `f32`, `k2` sur c3 ; identité au bit) et `soutenu_usb/tableau.md`
(tenue bridée à 4 fronts avec l'option, ×1,25 avec et sans l'option, températures, alimentation,
colonne « Hors rejeu »). Ce sont les mesures attendues au § 8.2 de `FF1_L8c_egaliseur.md`, et la
vérification du CALCUL de son § 5.4.

## 8. Limites et NOT RUN

- Tout sur l'appareil : NOT RUN (téléphone absent).
- Variante détachée : survie au débranchement NOT RUN ; la veille n'est pas empêchée, seulement
  détectée par passe (§ 4.2), et pas entre deux passes.
- Un arrêt sans piège (SIGKILL, arrêt forcé sous Windows) laisse le dossier sur le téléphone :
  aucune parade possible côté PC ; le refus du banc suivant (code 3) et `rapatrier` le traitent.
- Les relevés lancent `dumpsys` pendant les passes (deux appels toutes les 30 s), comme les
  scripts du matin : petite charge en plus, non chiffrée.
- Les durées du § 7 transposent des mesures sans l'option ; l'option ajoute au plus quelques
  secondes par étape `stages` (étalonnage ×1,5 environ sur une vingtaine d'états).
- Le faux téléphone exécute le binaire Windows : il éprouve l'enchaînement, le nettoyage, la
  reprise et le masquage, pas le comportement de toybox ni d'Android (`timeout -k`, `setsid`,
  `pidof`, `pkill`, `cut` sur `/proc/PID/stat` sont ceux de toybox et du noyau sur l'appareil) ;
  la veille n'y est pas simulée (seul le calcul du tableau l'est, durée murale allongée).
- Caméra arrêtée, processus lancé par `adb shell` : mêmes réserves que le rapport du matin.

## 9. Corrections après relecture

Relecture adverse du premier état : cinq défauts importants, quatre mineurs. Chacun est traité.

| # | Constat | Suite |
|---|---|---|
| 1 | « Veille cumulée » par `/proc/uptime` ne pouvait rien voir : `/proc/uptime` suit `CLOCK_BOOTTIME`, qui compte la veille | **Corrigé.** Relevé `uptime` et colonne retirés ; détection par passe : `mur_s` (`date`) moins `replay_wall_s` + vidange + amorçage (`Instant`, `CLOCK_MONOTONIC`), colonne « Hors rejeu », « VEILLE ? » au-delà de 5 s (§ 4.2) ; test : durée murale allongée de 60 s sur une passe, seule celle-ci est marquée |
| 2 | Le piège remettait les signaux par défaut et rapatriait avant d'arrêter : un second signal laissait le dossier et le plan | **Corrigé.** Signaux ignorés dès l'entrée du piège (et de la fonction de signal) ; ordre : arrêt, rapatriement borné à 60 s, suppression, vérification ; test : deux TERM, le second pendant un rapatriement ralenti (code 130, téléphone nettoyé, ligne finale) |
| 3 | Commandes de l'orchestrateur données au premier plan alors qu'elles peuvent dépasser 10 min | **Corrigé.** § 7 : commandes 1 et 3 en arrière-plan ; ligne finale `== FIN DU BANC : code N` dans tout journal ; reprise par `rapatrier` après un arrêt forcé |
| 4 | `rapatrier --dry-run` lançait un vrai `adb shell` et écrivait dans le dossier du banc | **Corrigé.** En dry-run : commande de présence affichée, journal sur la console seulement, état du banc non écrit ; test : aucune ligne ajoutée au journal d'appels du faux adb, `etat_banc.txt` et `journal.txt` inchangés |
| 5 | `run` et `soutenu` effaçaient sans contrôle un banc précédent, peut-être en cours | **Corrigé.** Contrôle de présence avant tout envoi, refus code 3 avec le dossier d'origine (`origine.txt` poussé avec le banc) ; plus de `rm -rf` à l'envoi ; mode « reliquat » de `rapatrier` pour un dossier de provenance inconnue ; tests : `run` pendant un `soutenu --detache` (refus, rien poussé, détaché intact) et reliquat (refus, puis rapatrié et nettoyé) |
| 6 | Numéro de `soutenu.pid` tué sans vérifier qu'il désigne encore le script ; fichier jamais effacé | **Corrigé.** `soutenu.pid` = numéro + date de départ (champ 22 de `/proc/PID/stat`) ; arrêt, vérification et suivi ne visent ce numéro que si la date concorde ; fichier effacé en fin de plan |
| 7 | Durée annoncée sous-estimée (attente, interrogation, ≈ 110 `adb pull` un par un) | **Corrigé.** Rapatriement en un seul `adb pull …/out/.` (forme éprouvée ce matin), reprise fichier par fichier seulement pour ce qui manque ; coûts fixes portés à 45 s (détail dans le script) : 23 min 53 s annoncées, borne haute 24 min 48 s affichée |
| 8 | Températures : valeur « Cached » prise sans le dire quand la section HAL n'a pas le nom | **Corrigé.** Valeur HAL seule ; à défaut, valeur en cache marquée « (cache) », sinon « ? » |
| 9 | Fraîcheur : `--no-build` inscrivait l'empreinte du dépôt pour un binaire venu d'ailleurs ; binaire Windows non contrôlé ; `Cargo.toml` racine et `.cargo/config` hors empreinte | **Corrigé** pour les deux premiers points : `prepare` exige que les deux binaires portent l'empreinte du dépôt (chaîne `VQ_BENCH_SOURCES` inscrite à la compilation), `run` et `verifier` contrôlent aussi `bin/vq_fast_bench.exe` contre le manifeste. **Réfuté** pour le troisième : `crates/fast/devbench/Cargo.toml` déclare sa propre table `[workspace]`, le `Cargo.toml` racine n'intervient donc pas dans sa compilation (seul le `Cargo.lock` racine, copié, compte, et il est dans l'empreinte) ; aucun `.cargo/config` n'existe dans le dépôt, ni dans `crates/fast`, ni dans `crates/fast/devbench` |
