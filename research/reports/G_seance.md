# Séance G du 2026-12-06 : rapport (critère de G, plages, prédictions)

Séance physique G, 2026-12-06 de 22 h 33 à 23 h 27 : un écran d'ordinateur (3200 × 2000, 120 Hz) émet
deux programmes FF1-H, un Galaxy S24+ TENU À LA MAIN les filme dans plusieurs modes de capture, l'un
après l'autre ; les images brutes sont rapatriées puis décodées HORS LIGNE sur l'ordinateur. Rapport
écrit le 2026-12-07 par délégation du propriétaire, selon `G_seance_mode_emploi.md` § 6, et révisé le
même jour après une relecture contradictoire (aucun chiffre du verdict n'en a changé).

Ce qui fait foi, gelé avant toute capture : `research/reports/data/g_seance/registre_G.json` (FIGÉ le
2026-12-06 à 22 h 30, commit `ec2a81c`, commit de base `2886173`), ADR 0013 (D-k1 à D-k7, Rév. d, e et
j), `ARCHITECTURES_plan.md` (R-1 à R-9), ADR 0012 (FF1-H), `FF1_A5_types_meles.md` § 1. Pièces de ce
rapport : `research/reports/data/g_seance_20261206/` (noté `data/` ci-dessous ; `LISEZMOI.md` y dit d'où vient
chaque fichier). Le dossier de séance (bruts, hors dépôt) est noté `<séance>`.

Étiquettes : **MESURE** = décodage hors ligne d'une capture réelle faite à la main, et admission d'un
type qui en découle ; **CALCUL** = P, S, η, bornes, débits NET D5, tout ce qui se calcule sur ces
mesures ; **REJEU** = `ff1-labreplay ff1-run` (diagnostic référencé hors ligne) ; **SIMULATION** = essai
croisé antérieur ; **HYPOTHÈSE** = explication non vérifiée ; **NOT RUN** = non fait. Les sorties du bilan
écrivent « SIMULATION » partout parce que l'outil a été écrit pour l'essai croisé : pour cette séance,
leurs décodages et admissions sont des MESURES, leurs P et S des CALCULS (mode d'emploi § 6). Une seule
séance, une seule prise par récepteur : aucune statistique de répétabilité n'est possible ni donnée.

## 1. Lecture rapide

**Démontré, selon la règle gelée :**

- **« G démontré hors ligne » pour G-C** (émission `E20261206-223329-GC`) **et pour G-A** (émission
  `E20261206-231249-GA`) : sur chaque émission, un seul processus émetteur, une étiquette, un programme,
  aucun redémarrage entre la première et la dernière prise ; les prises 3840 × 2160 et 1920 × 1080
  reconstruisent chacune le fichier (SHA-256 du registre), décodées à froid ; le mode faible a au plus la
  moitié du débit du fort (pour G-C, le point 4 est tenu parce que D(E3) = 0 Kio/s, la clause (a) n'étant
  pas jugeable ; en types lus : 105,4 ≤ 380,4 Kio/s) ; la prise 1920 × 1080 reconstruit aussi le fichier
  sans le type le plus dense (`--types exclude-densest`). Les cinq points de l'ADR 0013 Rév. e sont tenus
  pour les deux programmes (§ 4).

**Non démontré, selon la règle gelée :**

- **« G répliqué »** : non répliqué, pour G-C comme pour G-A. Aucune seconde émission n'a été filmée
  (priorité 3, omise).
- **« Plage large démontrée » (G-C)** : **non démontrée**. E3 (1920 × 1080 de près) ne compte pas : la
  clause (a) de D-k2 est « non jugeable » pour toute la prise GC-E3, car le rejeu avec égaliseur y rend
  le code 4 (12 états sur 1 161 en désaccord entre le rejeu en coset et le produit, tous sur le type
  `c2:2`) ; aucun type n'y est donc admis, D(E3) = 0 Kio/s. E4 ne compte pas faute de contiguïté.
- **Plage dynamique, variante du verdict** (types admis D-k2, clause (a) avec égaliseur) : **G-C : P = 1,0**
  dans les deux lectures (r_min = E2, 2560 × 1440 de près) ; **G-A : non calculable** dans les deux
  lectures (aucun récepteur de rang > 1 ne compte, pour la même raison qu'en G-C : clause (a) non
  jugeable sur GA-E3).
- Cette séance ne démontre ni deux récepteurs physiques, ni une réception simultanée, ni une réception
  en temps réel, ni une reprise après interruption (§ 10).

**Mesures marquantes (MESURE, décodage hors ligne) :** sept prises sur huit reconstruisent le fichier
avec le SHA-256 attendu (G-C : E1, E2, E3, E4, E5' ; G-A : E1, E3) ; GC-E5 (1280 × 720 à double distance)
est INCOMPLETE. E5' (640 × 360 de près) reconstruit le fichier en 42,97 s, mais son seul type lu, `c8:0`,
n'est pas admis (borne de Clopper-Pearson 0,0477 > 0,02).

**Prédictions du registre :** tenues en E1 (G-C et G-A) ; dépassées en E2 et E4 de G-C (un type de plus
que prédit) ; démenties en E5' (démenti attendu, décision D5) et en E5 ; démenties au sens de D-k2 en E3
(G-C et G-A), où aucun type n'est jugeable, alors que la lecture sans la clause (a) les tient. P prédite
à l'échelle mesurée (67,1 pour G-C, 4,4 pour G-A ; registre à 0,95 : 67,0 et 4,4) : démentie par la
variante du verdict. Coût au plus fort S prédit (52,5 % et 19,1 %) : **tenu dans la lecture retenue**
(clause (a) avec la GMI avec égaliseur, D1 ; pertes du code affiché lues sur le décodage du verdict) ;
**démenti** dans la lecture « pertes du rejeu en coset » pour G-A (4,5 %) et dans la lecture « rejeu sans
égaliseur » pour les deux programmes (44,0 % et 4,5 %) ; la règle gelée ne tranche pas laquelle fait foi
(à décider avant la prochaine séance, § 7 point 3 ; § 6, § 8).

**Lecture plus favorable, publiée à côté et jamais à la place :** si l'on jugeait la clause (a) des
prises 1920 × 1080 avec la GMI du rejeu pourtant non recevable (ou si l'on omettait cette clause), `c4:3`
et `c8:0` seraient admis en GC-E3 et `c2:0` en GA-E3 ; E3 et E4 de G-C et E3 de G-A compteraient, P vaudrait 7,2 (r_min = E4)
pour G-C et 4,4 (r_min = E3) pour G-A, et les conditions de la plage large seraient remplies. Ce n'est PAS
le verdict : selon la règle gelée, la plage large est non démontrée (§ 5, § 7).

## 2. Conditions

**Matériel.** Émetteur : écran principal de l'ordinateur (`\\.\DISPLAY1`), 3200 × 2000 pixels physiques,
120,00 Hz, échelle Windows 200 %, rendu Intel UHD Graphics, HDR inactif ; `vorqalux-tx` 0.2.1, profil
rapide, M = 20, tenue 6 (20 états/s nominaux), `--loop --duration 6000`. Récepteur : Galaxy S24+
(`samsung SM-S926B`, Android 17, API 37), application de capture du laboratoire (`com.vorqalux.lab`
0.1.0), caméra 0, 30 images/s, luminance seule (`chroma` faux) sur 1 octet par pixel (taille de
`luma.raw` = largeur × hauteur × images), pose 8 ms, ISO 110, mise au point verrouillée, plage AE
(30, 30), stabilisations optique et vidéo non demandées (`ois` et `vstab` faux) ; **téléphone tenu à la main, en paysage, sans
support** ; distance consignée 32 cm de près et 64 cm à double distance (estimations ; la fenêtre
d'échelle fait foi). Sources : `data/<émission>/emission_tx_out.txt`, `data/<émission>/<prise>/check.txt`,
`data/calculs/appareil.json` (extrait, sans numéro de série, des `meta.json` et `stats.json` de chaque
capture, dont les SHA-256 y sont donnés ; `run.json` n'est pas archivé : il porte le numéro de série).

**Émissions (MESURE, journal de l'émetteur).**

| Émission | Programme, fichier | États | Durée | Cadence | États prolongés | Fin |
|---|---|---|---|---|---|---|
| `E20261206-223329-GC` (G-C) | `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, `gC_512k.bin` 524 288 o (2 chunks), SHA-256 `f6b642de…a2ddd0` | 45 581 | 2 279,57 s | 19,995 états/s | 54 (0,12 %) | arrêt propre par `emission_arreter` à 23 h 11 min 32 s, ligne `end` écrite |
| `E20261206-231249-GA` (G-A) | `c2:3x10,c2:0x6`, `gA_12m.bin` 12 582 912 o (48 chunks), SHA-256 `fb46d22b…900b287` | 14 667 | 741,11 s | 19,790 états/s | 300 (2,05 %) | arrêté par Échap ou fermeture de la fenêtre APRÈS les deux prises ; fin constatée à 23 h 27 min 30 s, ligne `end` écrite, journal complet |

Sources : `data/<émission>/emission_start_end.jsonl` (lignes `start` et `end`), `emission_tx_out.txt`,
`emission.json`. Pour G-A, la part d'états prolongés (2,05 %) dépasse le critère de l'émetteur (≤ 2 %) ;
255 des 300 états prolongés tombent entre les états 9 000 et 9 999, après la dernière prise (l'émetteur
est relevé à l'état 7 984 environ 3 s après la fin de GA-E3 : `GA-E3/emission_prise.json →
apres.journal_dernier_seq`, marge de fin 3,04 s dans `check.txt`) ; pendant les prises : 1 sur 262
(GA-E1) et 3 sur 1 082 (GA-E3) (`check.txt` ; décompte par tranche de 1 000 états, CALCUL sur le journal
complet : `data/calculs/releves.json → prolonges_par_tranche_de_1000_etats`). La cause de ces états
prolongés n'est pas établie.

**Prises (MESURE).** Toutes au contrôle « OK », aucune image perdue, thermique « LIGHT » en fin de prise
(`check.txt`). Heures locales déduites (CALCUL) des horodatages Unix de `emission_prise.json` et de
l'écart entre `lance_unix` et `cree` de `emission.json`.

| Prise | Récepteur | Mode | Durée | Images | Avant → après la prise | Cadrages (essais, échelle éq. 4K du dernier) |
|---|---|---|---|---|---|---|
| GC-E4 | E4 | 1280 × 720 de près | 58 s | 1 742 | 22:37:15 → 22:38:20 | 3 essais, 0,9468 « bon » |
| GC-E1 | E1 | 3840 × 2160 de près | 19 s | 572 | 22:39:47 → 22:40:16 | 1, 0,9444 « bon » |
| GC-E3 | E3 | 1920 × 1080 de près | 58 s | 1 742 | 22:49:08 → 22:50:12 | 1, 0,9644 « bon » |
| GC-E5p | E5' | 640 × 360 de près | 58 s | 1 742 | 22:52:32 → 22:53:36 | 2, 0,9588 « bon » |
| GC-E5 | E5 | 1280 × 720 à double distance | 58 s | 1 742 | 22:56:07 → 22:57:12 | 2, 0,4758 « bon » (fenêtre 0,465 à 0,485) |
| GC-E2 | E2 | 2560 × 1440 de près | 20 s | 602 | 22:59:48 → 23:00:17 | 2, 0,9485 « bon » |
| GA-E1 | E1 | 3840 × 2160 de près | 13 s | 392 | 23:16:38 → 23:16:59 | 3, 0,9577 « bon » |
| GA-E3 | E3 | 1920 × 1080 de près | 54 s | 1 622 | 23:18:31 → 23:19:32 | 1, 0,9539 « bon » |

Tous les cadrages ont fini sur « bon » en 3 essais au plus ; les essais refusés (« trop près » ou « trop
loin ») sont listés dans `data/calculs/cadrages.csv`. L'échelle médiane MESURÉE sur chaque prise est au
§ 9 ; c'est elle qui sert aux prédictions.

**Binaires et registre.** `vorqalux.exe` `eb40b444…5d90a`, `vorqalux-tx.exe` `8b5e8010…a9346`,
`ff1-labreplay.exe` `ec1f1ae4…7f3a0` (SHA-256 complets : `data/LISEZMOI.md`), relus le 2026-12-07 dans
`<séance>/bin` : identiques au registre. Bilan gelé `ff1h_croise_bilan.py` (`bd6aec51…0116d`, copie
`<séance>/gel-ec2a81c/bilan/`, identique à `tools/` jusqu'au 2026-12-07), fonction de prédiction figée
`apres_c0_registre.py` (`a3ba0a6c…9da406`). Registre `registre_G.json` FIGÉ (SHA-256 `eaff331a…04e3b5`) ;
`geler_registre_G.py --verifier` : code 0 avant et après l'écriture de ce rapport.

**Note du 2026-12-07 (retrait du tiret cadratin).** Ce jour, par délégation du propriétaire, le
caractère U+2014 a été remplacé par un trait d'union dans les fichiers texte du dépôt, archive de la
séance comprise : 55 sorties brutes archivées n'en diffèrent que par ce caractère, déclaré dans
`data/g_seance_20261206/manifeste.csv` (sommes recalculées ; détail dans `data/g_seance_20261206/LISEZMOI.md`).
`research/tools/ff1h_croise_bilan.py` diffère depuis de la copie gelée par sa ligne 655 (même remplacement,
dans un message affiché) ; l'empreinte `bd6aec51…0116d` de la copie gelée ne change pas. Le registre `registre_G.json` n'a
pas changé ; il se vérifie au commit étiqueté `seance-G-registre-verifie` (`78e772c`). À HEAD,
`--verifier` ne concorde plus (empreinte des sources, `git/empreinte_sources`), ce qui est attendu ; la
vérification partielle `--sans-binaires --sans-sources` rend 0 (TEST du 2026-12-07).

**Non filmé, et pourquoi.** GC-E6 (640 × 360 à double distance, point négatif prédit), GA-E4 (1280 × 720,
point négatif prédit), les secondes émissions (groupes 5, 7 et 8 : GA-E1b, GA-E3b, GC-E1b, GC-E3b,
GC-E4b) et les prises témoins FF1 à un code (groupe 6 : GT-r3, GT-t0) : toutes de priorité 3, omises selon
la règle d'omission du mode d'emploi (§ 3 et § 4 : GC-E6 seulement avec au moins 108 min annoncées ; G-A
avant toute priorité 3). La durée annoncée par le propriétaire n'est pas consignée dans les pièces
archivées. Conséquence : « G répliqué » n'est pas jugeable, et les prédictions de GC-E6 et GA-E4 ne sont
pas confrontées (NOT RUN).

**Incidents.** (1) Pendant le rapatriement du deuxième groupe de prises, la tâche de suivi du
rapatriement a été arrêtée faute de mémoire ; le rapatriement a continué, puis `fin`, relancé au premier
plan, a tout vérifié (tailles, SHA-256 ; code 0) ; aucune perte (entrée de 23 h 32 de `STATUS.md`).
(2) L'émetteur de G-A a été arrêté par Échap ou fermeture de la fenêtre à 23 h 25 min 11 s (fin de la
ligne `end` : 741,11 s après le premier état), soit 5 min 39 s APRÈS la fin de la dernière prise de cette
émission (GA-E3, 23 h 19 min 32 s) ; `emission_arreter` l'a constaté à 23 h 27 min 30 s (« émetteur déjà
arrêté seul »). La cause de cet arrêt n'est pas établie par les pièces (Échap ou fermeture de la fenêtre,
geste non consigné). Aucune prise n'en est affectée : les deux prises sont encadrées par des relevés de
l'émetteur vivant, même émission, sans ligne `end` (§ 4, point 1).

## 3. Résultats par émission et par récepteur (MESURE ; D, η, borne : CALCUL)

Colonnes : statut et SHA-256 du décodage du VERDICT (`fast-decode --neighbor-eq`) ; débit de fichier et
durée de reconstruction = taille du fichier / temps capteur de la première image utile au fichier
complet, hors ligne (ce n'est pas une réception en temps réel) ; « lus » = types à pertes ≤ 10 % ;
D(r) = somme des NET D5 (CALCUL, cadence d'états mesurée) des types admis par D-k2 complète ; η_r =
D(r) / plus grand NET D5 plein temps des types admis. Sources : `data/<émission>/bilan_sortie.txt`,
`bilan.json`, `<prise>/dec_eq/types.csv`, `<prise>/ff1run_eq/types_rejeu.csv`, `<prise>/ff1run/types_rejeu.csv`.

### 3.1 G-C (`E20261206-223329-GC`, 45 581 états, fichier de 2 chunks)

| Récepteur (prise) | Statut | Fichier | Types lus | D(r) admis D-k2 | η_r | Sans égaliseur (statut, durée, types lus) |
|---|---|---|---|---|---|---|
| E1 (GC-E1, 3840 × 2160) | PASS, SHA-256 attendu | 698,2 Kio/s en 0,73 s | c2:3, c2:2, c4:3, c8:0 | 760,8 Kio/s | 0,475 | PASS, 0,73 s, les quatre |
| E2 (GC-E2, 2560 × 1440) | PASS | 808,4 Kio/s en 0,63 s | les quatre | 760,8 Kio/s | 0,475 | PASS, 1,47 s, c4:3 et c8:0 |
| E3 (GC-E3, 1920 × 1080) | PASS | 313,5 Kio/s en 1,63 s | c4:3, c8:0 (D lus 105,4) | **0** (clause (a) non jugeable) | 0 | PASS, 4,43 s, c4:3 et c8:0 |
| E4 (GC-E4, 1280 × 720) | PASS | 114,6 Kio/s en 4,47 s | c4:3, c8:0 | 105,5 Kio/s | 0,280 | PASS, 4,47 s, c4:3 et c8:0 |
| E5' (GC-E5p, 640 × 360) | PASS | 11,9 Kio/s en 42,97 s | c8:0 | **0** (c8:0 refusé par (c)) | 0 | PASS, 43,57 s, c8:0 |
| E5 (GC-E5, 1280 × 720, double distance) | **INCOMPLETE** (0 chunk sur 2) | non reconstruit | aucun | 0 | 0 | INCOMPLETE |

Pour G-C, les durées de reconstruction de E1 à E4 (0,63 à 4,47 s) sont sous 5 s : leur débit de fichier
n'est pas une grandeur significative (D-k7) et n'est donné qu'en information.

Admission D-k2 clause par clause (a : R / GMI avec égaliseur ≤ 0,80 ; b : pertes ≤ 10 % ; c : borne
haute de Clopper-Pearson à 95 % ≤ 2 % sur au moins 300 blocs des colonnes « 4 marqueurs », décision D2).
« n.j. » = non jugeable ; « n.r. » = GMI non recevable.

| Récepteur | Type | NET D5 (Kio/s) | Blocs décodés / affichés | Pertes | 4 marqueurs perdus / blocs | Borne CP95 | GMI avec égaliseur (R / GMI) | GMI sans égaliseur | a | b | c | Admis D-k2 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E1 | c2:3 | 400,68 | 5 664 / 5 664 | 0,00 % | 0 / 5 664 | 0,0005 | 0,9232 (0,722) | 0,7922 | oui | oui | oui | **oui** |
| E1 | c2:2 | 254,54 | 4 260 / 4 260 | 0,00 % | 0 / 4 260 | 0,0007 | 0,9237 (0,619) | 0,7911 | oui | oui | oui | **oui** |
| E1 | c4:3 | 94,21 | 1 330 / 1 330 | 0,00 % | 0 / 1 330 | 0,0022 | 0,9988 (0,667) | 0,9986 | oui | oui | oui | **oui** |
| E1 | c8:0 | 11,35 | 360 / 360 | 0,00 % | 0 / 360 | 0,0083 | 0,9992 (0,334) | 0,9991 | oui | oui | oui | **oui** |
| E2 | c2:3 | 400,66 | 5 900 / 5 900 | 0,00 % | 0 / 5 900 | 0,0005 | 0,8818 (0,756) | 0,6188 | oui | oui | oui | **oui** |
| E2 | c2:2 | 254,53 | 4 560 / 4 560 | 0,00 % | 0 / 4 560 | 0,0007 | 0,8822 (0,648) | 0,6197 | oui | oui | oui | **oui** |
| E2 | c4:3 | 94,21 | 1 414 / 1 414 | 0,00 % | 0 / 1 414 | 0,0021 | 0,9989 (0,667) | 0,9988 | oui | oui | oui | **oui** |
| E2 | c8:0 | 11,35 | 375 / 375 | 0,00 % | 0 / 375 | 0,0080 | 0,9993 (0,334) | 0,9993 | oui | oui | oui | **oui** |
| E3 | c2:3 | 400,10 | 12 / 17 169 | 99,93 % | 17 157 / 17 169 | 0,9996 | 0,6446 (n.r.) | 0,4097 | n.j. | non | non | non |
| E3 | c2:2 | 254,17 | 8 320 / 13 020 | 36,10 % | 4 700 / 13 020 | 0,3680 | 0,6344 (n.r.) | 0,4088 | n.j. | non | non | non |
| E3 | c4:3 | 94,07 | 4 060 / 4 060 | 0,00 % | 0 / 4 060 | 0,0007 | 0,9985 (n.r.) | 0,9954 | n.j. | oui | oui | **non jugeable (a)** |
| E3 | c8:0 | 11,33 | 1 089 / 1 089 | 0,00 % | 0 / 1 089 | 0,0027 | 0,9991 (n.r.) | 0,9990 | n.j. | oui | oui | **non jugeable (a)** |
| E4 | c2:3 | 400,45 | 0 / 17 110 | 100 % | 17 110 / 17 110 | 1,0000 | 0,2289 (2,912) | 0,1713 | non | non | non | non |
| E4 | c2:2 | 254,39 | 0 / 13 080 | 100 % | 13 080 / 13 080 | 1,0000 | 0,2445 (2,337) | 0,1738 | non | non | non | non |
| E4 | c4:3 | 94,16 | 4 074 / 4 074 | 0,00 % | 0 / 4 074 | 0,0007 | 0,9877 (0,675) | 0,8342 | oui | oui | oui | **oui** |
| E4 | c8:0 | 11,34 | 1 089 / 1 089 | 0,00 % | 0 / 1 089 | 0,0027 | 0,9989 (0,334) | 0,9988 | oui | oui | oui | **oui** |
| E5' | c2:3 | 400,10 | 0 / 17 110 | 100 % | 17 110 / 17 110 | 1,0000 | 0,0313 (21,311) | 0,0301 | non | non | non | non |
| E5' | c2:2 | 254,17 | 0 / 13 080 | 100 % | 13 080 / 13 080 | 1,0000 | 0,0336 (16,992) | 0,0304 | non | non | non | non |
| E5' | c4:3 | 94,07 | 0 / 4 074 | 100 % | 4 074 / 4 074 | 1,0000 | 0,2780 (2,398) | 0,2120 | non | non | non | non |
| E5' | c8:0 | 11,33 | 1 046 / 1 086 | 3,68 % | 40 / 1 086 | 0,0477 | 0,9893 (0,337) | 0,9212 | oui | oui | **non** | **non** |
| E5 | c2:3 | 400,45 | 0 / 17 169 | 100 % | 15 930 / 15 930 | 1,0000 | 0,0190 (35,060) | 0,0208 | non | non | non | non |
| E5 | c2:2 | 254,39 | 0 / 13 080 | 100 % | 12 120 / 12 120 | 1,0000 | 0,0282 (20,266) | 0,0274 | non | non | non | non |
| E5 | c4:3 | 94,16 | 0 / 4 074 | 100 % | 3 346 / 3 346 | 1,0000 | 0,1797 (3,710) | 0,1655 | non | non | non | non |
| E5 | c8:0 | 11,34 | 464 / 1 086 | 57,27 % | 568 / 1 032 | 0,5762 | 0,9503 (0,351) | 0,8922 | oui | non | non | non |

NET D5 (CALCUL) : NET D5 du type à la cadence d'états mesurée de chaque prise, publié pour chaque type,
admis ou non (`bilan_sortie.txt` ; `calculs_rapport.json → recepteurs → net_d5_par_type_kio_s`). GMI sans
égaliseur de E2 : rejeu `ff1run/` au code 4 (9 états `c2:2` en désaccord, `GC-E2/ff1run/verdict.json`,
§ 7) ; publiée pour information, jamais jugée. D-k7 par récepteur, variante du verdict
(`data/calculs/calculs_rapport.json`) :

| Récepteur | (i) fichier | (ii) contiguïté | (iii) D ≥ 10,67 | (iv) η ≥ 0,25 | (v) F ≥ 2 chunks | Compte (retenue / stricte) |
|---|---|---|---|---|---|---|
| E1 | oui | sans objet | 760,8 oui | 0,475 oui | oui | oui / oui |
| E2 | oui | oui | 760,8 oui | 0,475 oui | oui | oui / oui |
| E3 | oui | oui | **0 non** | **0 non** | oui | **non / non** |
| E4 | oui | **non** (E3 filmé ne compte pas) | 105,5 oui | 0,280 oui | oui | non / non |
| E5' | oui | non | 0 non | 0 non | oui | non / non |
| E5 | **non** | non | 0 non | 0 non | oui | non / non |

### 3.2 G-A (`E20261206-231249-GA`, 14 667 états, fichier de 48 chunks)

| Récepteur (prise) | Statut | Fichier | Types lus | D(r) admis D-k2 | η_r | Sans égaliseur |
|---|---|---|---|---|---|---|
| E1 (GA-E1, 3840 × 2160) | PASS, SHA-256 attendu | **1 401,7 Kio/s en 8,77 s** | c2:3, c2:0 | 1 291,8 Kio/s | 0,809 | PASS, 1 396,4 Kio/s en 8,80 s, les deux |
| E3 (GA-E3, 1920 × 1080) | PASS | **364,3 Kio/s en 33,73 s** | c2:0 (D lus 294,1) | **0** (clause (a) non jugeable) | 0 | PASS, 320,8 Kio/s en 38,30 s, c2:0 |

| Récepteur | Type | NET D5 (Kio/s) | Blocs décodés / affichés | Pertes | 4 marqueurs perdus / blocs | Borne CP95 | GMI avec égaliseur (R / GMI) | GMI sans égaliseur | a | b | c | Admis D-k2 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E1 | c2:3 | 998,27 | 9 617 / 9 617 | 0,00 % | 0 / 9 617 | 0,0003 | 0,9298 (0,717) | 0,8127 | oui | oui | oui | **oui** |
| E1 | c2:0 | 293,54 | 5 684 / 5 684 | 0,00 % | 0 / 5 684 | 0,0005 | 0,9268 (0,360) | 0,8114 | oui | oui | oui | **oui** |
| E3 | c2:3 | 1 000,21 | 5 128 / 39 884 | 87,14 % | 34 756 / 39 884 | 0,8742 | 0,6826 (n.r.) | 0,4539 | n.j. | non | non | non |
| E3 | c2:0 | 294,11 | 23 490 / 23 490 | 0,00 % | 0 / 23 490 | 0,0001 | 0,6808 (n.r.) | 0,4537 | n.j. | oui | oui | **non jugeable (a)** |

D-k7, variante du verdict : E1 compte (D 1 291,8 ; η 0,809 ; F = 48 chunks) ; E3 ne compte pas (D = 0,
η = 0). Débit de fichier (MESURE hors ligne, les deux durées dépassent 5 s et la plus longue est sous
60 s) : plage en débit de fichier P_fichier = 1 401,7 / 364,3 = **3,85** (CALCUL sur deux mesures).

## 4. Critère de G point par point (ADR 0013 Rév. e ; `registre_G.json → critere_G`)

| Point | G-C | G-A |
|---|---|---|
| 1. Journal : une session, une étiquette, un programme, aucun redémarrage ni commande entre la première et la dernière prise | **Tenu.** 1 ligne `start`, 1 ligne `end`, 45 581 lignes d'état numérotées 0 à 45 580 sans trou, compteurs 337 238 869 à 337 284 449 contigus, une étiquette `aa4f48cb76caa397`, un programme ; pour chacune des six prises, émetteur vivant avant et après, même émission courante, même ligne `start` (SHA-256 `5a20fbf1…`), pas de ligne `end` ; l'émetteur ne reçoit aucune commande (protocole sans retour) | **Tenu.** 1 `start`, 1 `end`, 14 667 états 0 à 14 666 sans trou, compteurs 3 909 466 376 à 3 909 481 042 contigus, étiquette `8472ff1e78b24bc6`, un programme ; GA-E1 et GA-E3 : émetteur vivant avant et après, même ligne `start` (`0c581a50…`), pas de ligne `end` ; arrêt de l'émetteur 5 min 39 s après la dernière prise |
| 2. Première prise valide 3840 × 2160 et 1920 × 1080 : fichier, SHA-256 du registre, à froid | **Tenu.** GC-E1 et GC-E3 PASS, SHA-256 `f6b642de…` relu ; chaque décodage part d'un dossier neuf (`--force`) et n'a vu qu'une capture (`reprise.json`) | **Tenu.** GA-E1 et GA-E3 PASS, SHA-256 `fb46d22b…` relu, à froid |
| 3. Définition du mode faible ≤ moitié du fort | **Tenu** (1920 face à 3840) | **Tenu** |
| 4. Débit du mode faible ≤ moitié du fort | **Tenu** : D(E3) = 0 Kio/s ≤ ½ × 760,8 = 380,4 (NET D5, variante du verdict). Tenu aussi sans la clause (a) et en types lus (105,4 ≤ 380,4). Dans la variante du verdict, il est tenu parce que E3 n'a aucun type admis (clause (a) non jugeable), et non par une mesure du débit de E3 | **Tenu** : débit de fichier E3 364,3 ≤ ½ × 1 401,7 = 700,9 Kio/s ; les deux durées (8,77 et 33,73 s) dépassent 5 s |
| 5. Prise 1920 × 1080 redécodée avec `--types exclude-densest` : fichier dans la durée de la prise | **Tenu** : `c2:2,c4:3,c8:0` sans `c2:3`, PASS en 2,20 s (prise de 58 s) | **Tenu** : `c2:0` seul, PASS en 38,93 s (prise de 54 s) |
| Échecs de la Rév. e (condition manquante ; mode faible ne reconstruisant qu'avec le type dense ; émetteur relancé ou touché ; mode, programme ou fichier différent du registre) | aucun constaté | aucun constaté, dans la lecture suivante : l'échec « émetteur relancé ou touché dans une émission » est lu, comme le point 1, entre la première et la dernière prise. La cause de l'arrêt de l'émetteur (Échap ou fermeture de la fenêtre, 23 h 25 min 11 s) et celle des 255 états prolongés des états 9 000 à 9 999 ne sont pas établies ; ces faits sont postérieurs à la dernière prise (relevée à l'état 7 984) et ne touchent pas cette lecture |
| **G démontré hors ligne** | **oui** | **oui** |
| **G répliqué** | **non** : aucune seconde émission G-C filmée (groupes 7 et 8, priorité 3, omis) ; aucune répétition n'a donc échoué ni réussi | **non** : aucune seconde émission G-A filmée (groupe 5, omis) |
| **Plage large démontrée** (G-C seulement) | **non démontrée** : E3 ne compte pas (D(E3) = 0 < 10,67 Kio/s et η = 0 < 0,25, clause (a) non jugeable pour toute la prise GC-E3) ; E4 ne compte pas (contiguïté, D-k7 (ii)) ; E1 et E2 comptent | sans objet (« G démontré par G-A seul ne démontre pas la plage large ») |

Sources : `data/calculs/releves.json` (journaux, émission avant et après chaque prise),
`data/<émission>/<prise>/emission_prise.json`, `dec_eq/summary.txt`, `dec_xd/summary.txt`,
`dec_eq/reprise.json`, `bilan_sortie.txt` (ligne « critère de G »).

Le « VERDICT (SIMULATION) : FAIL » de la sortie du bilan de G-C a pour seul motif « E5 (flou 0) prédit
lecteur, statut INCOMPLETE » : c'est la prédiction démentie de E5 (§ 6), sans effet sur « G démontré » ni
sur « plage large » ; ce verdict de l'outil n'est pas le critère de G (mode d'emploi § 6).

**Conclusion imposée, G-C** (`critere_G_complements → conclusion_imposee` et `conclusion_clause_P_D3`) :

> G démontré hors ligne : un appareil (Galaxy S24+), tenu à la main, deux modes de capture (3840 × 2160
> et 1920 × 1080) filmés en séquence, décodage hors ligne sur PC, sur une même émission ; signal FF1-H :
> programme périodique de N types (cellule, code) en partage du temps, fixé avant l'émission, une seule
> session et une seule étiquette ; sans retour ni changement de programme ; non répliqué ; plage large
> non démontrée : E3 (1920 × 1080 de près) ne compte pas, D(E3) = 0 Kio/s < 10,67 Kio/s et η = 0 < 0,25,
> la clause (a) de D-k2 étant non jugeable pour toute la prise (rejeu avec égaliseur au code 4, 12 états
> en désaccord entre le rejeu en coset et le produit), et E4 ne compte pas faute de contiguïté ; plage
> dynamique P = 1,0 (lecture retenue, r_min = E2, D(r_min) = 760,8 Kio/s) ; P = 1,0 (lecture stricte,
> r_min = E2, D(r_min) = 760,8 Kio/s) (NET D5, CALCUL sur décodages mesurés) ; décision prise le
> 2026-12-06 après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet ; l'ordre entre deux
> récepteurs de même échelle n'était écrit nulle part et deux pièces de la chaîne le tranchaient en sens
> contraire ; de 3840 × 2160 de près à 2560 × 1440 de près ; D(r_min) = 760,8 Kio/s ; F = 2 chunks
> (512 Kio) ; écran 3200 × 2000 ; η par récepteur : E1 0,475, E2 0,475, E3 0, E4 0,280, E5' 0, E5 0 ;
> coût au plus fort S = 52,5 % (lecture retenue ; 52,5 % dans la lecture « pertes du rejeu en coset »,
> 44,0 % dans la lecture « rejeu sans égaliseur » ; la règle gelée ne tranche pas, § 8) ; pour G-C, deux
> chunks n'exercent la reconstruction par fragments qu'au minimum.

**Conclusion imposée, G-A** (la clause de plage de la conclusion imposée ne vise que G-C ; la plage de
G-A est publiée au § 5) :

> G démontré hors ligne : un appareil (Galaxy S24+), tenu à la main, deux modes de capture (3840 × 2160
> et 1920 × 1080) filmés en séquence, décodage hors ligne sur PC, sur une même émission ; signal FF1-H :
> programme périodique de N types (cellule, code) en partage du temps, fixé avant l'émission, une seule
> session et une seule étiquette ; sans retour ni changement de programme ; non répliqué.

Plage de G-A dans la forme de la règle D3, en information : P non calculable (lecture retenue : aucun
récepteur de rang > 1 ne compte, E3 n'ayant aucun type admis, clause (a) non jugeable) ; P non calculable
(lecture stricte : même raison) ; décision prise le 2026-12-06 après la SIMULATION au flou 0,4, où E5'
refuse c8:0 et E5 l'admet ; l'ordre entre deux récepteurs de même échelle n'était écrit nulle part et deux
pièces de la chaîne le tranchaient en sens contraire.

## 5. Plages : toutes les variantes du bilan (CALCUL sur décodages mesurés)

Planchers de D-k7 (registre `planchers_D_k7`) : D(r) ≥ 10,67 Kio/s, η_r ≥ 0,25, F ≥ 2 chunks,
contiguïté par rang (décision D3 : E5' et E5 au rang 5). **La variante du verdict est « types admis
D-k2, clause (a) avec égaliseur »** ; les autres sont publiées en information. Le coût au plus fort S
écrit par le bilan est calculé au code affiché `c2:3` ; le § 8 montre que c'est aussi NET*(E1) dans la
lecture retenue, mais pas dans deux autres lectures nommées (« pertes du rejeu en coset » : S = 4,5 %
pour G-A ; « rejeu sans égaliseur » : 44,0 % pour G-C et 4,5 % pour G-A).

| Programme | Variante | Lecture retenue | Lecture stricte | S |
|---|---|---|---|---|
| G-C | **types admis D-k2, clause (a) avec égaliseur (VERDICT)** | **P = 1,0** (r_min = E2, D = 760,8) | **P = 1,0** (r_min = E2, D = 760,8) | 52,5 % |
| G-C | types lus (pertes ≤ 10 %) | P = 67,1 (r_min = E5', D = 11,3) | P = 7,2 (r_min = E4, D = 105,5) | 52,5 % |
| G-C | types admis sans la clause (a) (« admis SIMULATION » de l'outil : b et c) | P = 7,2 (r_min = E4) | P = 7,2 (r_min = E4) | 52,5 % |
| G-C | sans égaliseur, types lus | P = 67,1 (r_min = E5') | P = 7,2 (r_min = E4) | 52,5 % |
| G-C | sans égaliseur, types admis sans la clause (a) | P = 7,2 (r_min = E4) | P = 7,2 (r_min = E4) | 52,5 % |
| G-A | **types admis D-k2, clause (a) avec égaliseur (VERDICT)** | **non calculable** (aucun récepteur de rang > 1 ne compte) | **non calculable** (même raison) | 19,1 % |
| G-A | types lus ; admis sans (a) ; sans égaliseur (les quatre) | P = 4,4 (r_min = E3, D = 294,1) | P = 4,4 (r_min = E3) | 19,1 % |

Sources : `data/<émission>/bilan_sortie.txt`, `bilan.json → plages`. En lecture « types lus », la valeur
67,1 de G-C ne confirme pas la prédiction 67,0 : elle fait compter E5' sur un type lu mais refusé par
la clause (c), et ne demande aucune admission en E3 ni en E4 ; ce n'est pas la variante du verdict.

Décomposition de P (D-k7, CALCUL, `calculs_rapport.json`) avec D*(r) = meilleur FF1 à un type prédit par la
fonction figée à l'échelle mesurée (à 20 états/s) : variante du verdict de G-C, P = [D*(E1) / D*(E2)] ×
[η^menu(E1) / η^menu(E2)] = [1 601,3 / 1 356,4] × [0,475 / 0,561] = 1,1806 × 0,8467 = 1,0 ; variante sans la
clause (a), P = [1 601,3 / 349,3] × [0,475 / 0,302] = 4,584 × 1,573 = 7,21. η^menu (CALCUL, D*(r) entre
parenthèses) : G-C E1 0,475 (1 601,3, c2:3), E2 0,561 (1 356,4, c2:2), E3 0 (1 193,1, c2:1, HYPOTHÈSE
croisée ; 0,088 sans la clause (a)), E4 0,302 (349,3, c3:0, croisée), E5' et E5 0 (77,1, c6:0, croisée) ;
G-A E1 0,807, E3 0 (1 356,4, c2:2, croisée ; 0,217 sans la clause (a)).

**Lecture hors règle** (ni gelée ni retenue, publiée pour qu'aucune lecture ne soit cachée) : clause (a)
des prises 1920 × 1080 jugée avec la GMI du rejeu NON RECEVABLE prise telle quelle : GC-E3 `c4:3`
R / GMI = 0,668 et `c8:0` 0,334, admis ; GA-E3 `c2:0` 0,490, admis (`calculs_rapport.json →
lecture_GMI_non_recevable`). Elle donne les mêmes plages que la variante sans la clause (a) : G-C P = 7,2
(r_min = E4) et G-A P = 4,4 (r_min = E3), dans les deux lectures, et E1, E2, E3 et E4 compteraient. Dans
cette lecture, les conditions de la plage large seraient remplies ; selon la règle gelée, elle est **non
démontrée**.

## 6. Prédictions du registre confrontées aux mesures

La fonction figée (`apres_c0_registre.py`, SHA-256 contrôlé contre le registre) est exécutée telle quelle
à l'échelle médiane MESURÉE de chaque prise (§ 9 ; pixels de capteur par pixel d'écran), règle unique ;
D(r) prédit = sa sortie × cadence d'états mesurée / 20. Jugement par type (Rév. e) : « tenue » si
l'ensemble admis est l'ensemble prédit, « dépassée » s'il y a un type de plus, « démentie » s'il en
manque un. Les prédictions croisées (HYPOTHÈSE croisée) sont confrontées à part (lignes marquées).
Sources : `data/calculs/predictions.json`, `predictions_echelle_mesuree.csv` ; prédictions à 0,95 du
registre : `registre_G.json → programmes → predictions_0_95`.

| Prise | Échelle mesurée (s_mode) | Prédit à l'échelle mesurée (nature) | D prédit | Admis D-k2 (MESURE) | D mesuré | Jugement | Sans la clause (a) | Registre à 0,95 |
|---|---|---|---|---|---|---|---|---|
| GC-E1 | 0,9372 | c2:3, c2:2, c4:3, c8:0 (même cellule) | 760,8 | les quatre | 760,8 | **tenue** | tenue | mêmes types, 760,1 |
| GC-E2 | 0,6286 | c2:2, c4:3, c8:0 (même cellule) | 360,1 | les quatre | 760,8 | **dépassée** (c2:3 en plus) | dépassée | mêmes types, 359,8 |
| GC-E3 | 0,4725 | c4:3, c8:0 (même cellule) | 105,4 | aucun (non jugeable (a)) | 0 | **démentie** au sens de D-k2 (aucune clause mesurée ne refuse c4:3 ni c8:0) | tenue (105,4) | mêmes types, 105,5 |
| GC-E4 | 0,3145 | c8:0 (croisée) | 11,3 | c4:3, c8:0 | 105,5 | **dépassée** (c4:3 en plus), croisée | dépassée | c8:0, 11,3 |
| GC-E5p | 0,1600 | c8:0 (croisée) | 11,3 | aucun | 0 | **démentie** (c8:0 refusé par (c)), croisée, attendue (D5) | démentie | c8:0, 11,3 |
| GC-E5 | 0,1641 | c8:0 (croisée) | 11,3 | aucun (INCOMPLETE) | 0 | **démentie**, croisée | démentie | c8:0, 11,3 |
| GA-E1 | 0,9565 | c2:3, c2:0 (même cellule) | 1 291,8 | les deux | 1 291,8 | **tenue** | tenue | mêmes types, 1 295,1 |
| GA-E3 | 0,4852 | c2:0 (croisée) | 294,1 | aucun (non jugeable (a)) | 0 | **démentie** au sens de D-k2, croisée (aucune clause mesurée ne refuse c2:0) | tenue (294,1) | c2:0, 294,3 |

Variantes publiées par la fonction, en information : prudente (GC-E1 et GA-E1 sans `c2:3` ; GA-E3
aucun type) ; sans égaliseur (GC-E1 et GA-E1 sans `c2:3`, GC-E2 sans `c2:2`). Le détail par type (pixels
de mode par cellule, information interpolée, nature) est dans `predictions.json → detail`. Deux
sous-estimations nettes de l'information par la règle : en E2, à 1,257 px de mode par cellule, I = 0,806
prédit contre une GMI avec égaliseur mesurée de 0,882 sur `c2:3` (même cellule) ; en E4, à 1,258 px,
I = 0,791 prédit (croisée) contre 0,988 mesuré sur `c4:3`.

**Prédictions d'ensemble.** P prédite à l'échelle mesurée (CALCUL, `calculs_rapport.json →
P_predite_echelle_mesuree`) : G-C 67,1 (r_min = E5, D prédit 11,34 Kio/s, lectures retenue et stricte ;
à rang égal, r_min est le récepteur de plus grand D, règle du bilan gelé ; avec E5', D prédit 11,33 :
67,1 aussi), G-A 4,4 (r_min = E3, 1 291,81 / 294,11) ; registre à 0,95 : 67,0 et 4,4. Mesurée dans la
variante du verdict : 1,0 et non calculable : **démenties** (par la clause (a) non jugeable en E3, et pour
G-C par E5' et E5). S prédit 52,5 % et 19,1 % : **tenu dans la lecture retenue** (clause (a) avec la GMI
avec égaliseur, D1 ; pertes du code affiché lues sur le décodage du verdict : 52,5 % et 19,1 %) ;
**démenti** dans la lecture « pertes du rejeu en coset » pour G-A (4,5 % ; G-C y reste à 52,5 %) et dans la
lecture « rejeu sans égaliseur » (44,0 % et 4,5 %) ; la règle gelée ne tranche pas laquelle fait foi (à
décider avant la prochaine séance, § 7 point 3 ; détail au § 8).

Débit de fichier de G-A. Texte gelé (`critere_G_complements → debit_fichier_G_A → regle`) : « prédit
dans la fourchette [NET D5 ; brut efficace] des types admis, à la cadence d'états mesurée » (« brut
efficace » = NET D5 × 1,10, LECTURE du gel « à confirmer »). E1 : types admis = types prédits (`c2:3`,
`c2:0`), fourchette [1 291,8 ; 1 421,0] Kio/s, mesuré 1 401,7 : **tenue**. GA-E3 : aucun type admis
(clause (a) non jugeable), fourchette de la règle [0 ; 0], mesuré 364,3 : **au-dessus** (dépassée) ; en
information, fourchette des types prédits (`c2:0`) [294,1 ; 323,5], mesuré au-dessus aussi (les 5 128 blocs
`c2:3` décodés, type non admis, ont aussi servi au fichier). Fourchettes du registre à 0,95 : [1 295,1 ;
1 424,6] et [294,3 ; 323,7] ; mêmes jugements (`calculs_rapport.json → debit_fichier_G_A`).

**E5' (décision D5).** La prédiction de la règle (c8:0 admis, HYPOTHÈSE croisée) est **démentie**, comme la
SIMULATION au flou 0,4 le laissait attendre (`note_D5` : 60 / 1 089 blocs perdus, borne 0,0679) : mesuré
40 / 1 086 blocs perdus sur 4 marqueurs, borne 0,0477 > 0,02 ; (a) et (b) tenues (R / GMI 0,337 ; pertes
3,68 %). E5' reconstruit pourtant le fichier (42,97 s, 11,9 Kio/s, MESURE hors ligne). Selon D5, ce refus
est sans effet sur « G démontré » et sur « plage large démontrée ».

**E5 (1280 × 720 à double distance).** **Démentie** : INCOMPLETE, aucun chunk vérifié ; `c8:0` perd
57,27 % de ses blocs. C'est le seul motif du « FAIL » de l'outil. Son échelle mesurée (0,4923 éq. 4K,
s_mode 0,1641) est au-dessus de sa fenêtre (0,465 à 0,485) et proche de celle de E5' (0,1600), mais ses
indicateurs sont bien plus mauvais : rangées propres 0,398 contre 0,757, information mutuelle 0,045
contre 0,081 bit par cellule (sur la moyenne des observations d'un état), 828 observations d'identité
douteuse sur 1 376 contre 600 sur 1 460, 14 états incohérents (rejeu au code 6, recevable)
(`ff1run_eq/verdict.json`, `ff1run_eq/summary.txt`, `dec_eq/summary.txt`). La mise au point, verrouillée à
1,66 dioptrie (≈ 0,60 m), est cohérente avec la distance consignée de 64 cm ; 3,21 dioptries (≈ 0,31 m)
pour E5' à 32 cm (`check.txt`) : rien n'y indique un flou de mise au point. L'HYPOTHÈSE « même échelle de
mode, même lecture » (équivalence distance / mode, Rév. h) est contredite par cette paire de prises (une
prise chacune) ; la cause (optique à 64 cm, mode 720p, tenue à bout de bras) n'est pas établie.

## 7. Les prises 1920 × 1080 non recevables pour la clause (a)

**Ce que dit la règle gelée** (registre `admission_D_k2.a_recevabilite`, mode d'emploi § 6) : la GMI avec
égaliseur ne juge la clause (a) que si `ff1run_eq/verdict.json` atteste que le rejeu est la chaîne du
verdict : `exit_code` 0 ou 6, `agreement.states_disagree` = 0, `fast_decode.neighbor_eq` vrai,
`identical` = `compared` > 0, rapport `<prise>/dec_eq/rapport`. Sinon tous les types de la prise sont
« non jugeable (a) » et comptent 0. Ne jamais « réparer » en relançant avec d'autres options : rien n'a
été relancé.

**Ce que montrent les fichiers** (REJEU ; `data/<émission>/<prise>/ff1run_eq/verdict.json` et
`produit_rejeu.csv`) :

| | GC-E3 | GA-E3 |
|---|---|---|
| Code de retour du rejeu avec égaliseur | 4 | 4 |
| États comparés au produit ; en désaccord | 1 161 ; **12** | 1 081 ; **1** |
| Blocs de différence rejeu en coset / produit | 14 (2 états à 2 blocs, 10 à 1) | 1 |
| Type des états en désaccord | tous `c2:2` (12 des 217 états `c2:2`) | `c2:3` (1 des 676 états `c2:3`) |
| Blocs décodés par le produit / par le rejeu en coset, sur ce type | 8 320 / 8 306 | 5 128 / 5 127 |
| Rejeu réel (chaîne `BlockCodec` du code affiché) / produit | identiques (`real_block_diff` 0) | identiques |
| Charges fausses du produit ; étalonnages différents | 0 ; 0 | 0 ; 0 |
| Comparaison au rapport du verdict (`--fast-decode`) | 1 161 / 1 161 états identiques, égaliseur vrai | 1 081 / 1 081 identiques |
| Désaccord sur les types qui seraient admis | aucun (`c4:3`, `c8:0` : 0 écart) | aucun (`c2:0` : 0 écart) |
| Produit juste | oui : fichier reconstruit, SHA-256 attendu, aucune charge fausse | oui |

Dans chaque état en désaccord, le produit et le rejeu réel décodent le même nombre de blocs, le rejeu en
coset en décode un (ou deux) de moins, sans mot faux ; ces états sont au seuil (GC-E3 : de 6 à 46 blocs
non convergents sur 60 ; GA-E3 : 3 sur 59). **L'écart vient du rejeu en coset**, pas du produit ni de la chaîne de l'égaliseur :
étalonnages identiques, et, d'après le code source du rejeu (`crates/fast/labreplay/src/ff1run.rs`,
inchangé depuis le commit de base `2886173` du binaire gelé), la GMI avec égaliseur est calculée dans
`Track::process` (l. 510 à 538, GMI de l'état et GMI des cellules codées) sur les LLR de l'état et les
bits de la référence, AVANT et indépendamment du décodage en coset (l. 540 à 554) ; la GMI sans égaliseur l'est par `state_gmi` (l. 829, appelée
l. 1237), de même. La règle gelée ne retient pas cet argument pour la recevabilité : il ne change pas le
verdict, et la justesse de la GMI de `c4:3`, `c8:0` (GC-E3) et `c2:0` (GA-E3) reste, selon elle, non
démontrée. HYPOTHÈSE (non vérifiée, NOT
RUN) : le décodeur entier du rejeu en coset (mot nul, LLR signés par les bits affichés) n'est pas
exactement symétrique du décodage réel pour un bloc à la limite de convergence. Le même phénomène
apparaît SANS égaliseur sur GC-E2 (`ff1run/` code 4 : 9 états, 9 blocs, tous `c2:2`, sans effet sur le
verdict puisque cette GMI n'est jamais jugée), et n'apparaît pas sur GC-E3 sans égaliseur, où `c2:2`
n'est pas décodé du tout.

**Conséquence sur le verdict.** En GC-E3 et GA-E3, aucun type n'est admis par D-k2 : D(E3) = 0 dans les
deux programmes. Pour G-C, E3 ne compte pas, E4 perd la contiguïté, la plage large est non démontrée et
P du verdict tombe à 1,0 (r_min = E2) ; pour G-A, P du verdict est non calculable. « G démontré hors ligne »
n'est pas touché (les points 1 à 5 ne demandent pas d'admission, le point 4 de G-C reste tenu).

**À revoir AVANT une prochaine séance préenregistrée** (proposition datée du 2026-12-07, postérieure aux
mesures, faite par délégation du propriétaire ; elle ne change RIEN au verdict de cette séance) :

1. Règle : séparer ce qui atteste que le rejeu est la chaîne du verdict (comparaison `--fast-decode`
   identique, étalonnages identiques, rejeu réel identique au produit, aucune charge fausse) de l'écart
   de décodage du rejeu en coset ; et juger la recevabilité PAR TYPE (un écart sur `c2:2`, type refusé par
   ses pertes, ne dit rien de la GMI de `c4:3`), avec une tolérance écrite d'avance pour l'écart en coset.
2. Outil : faire écrire par `ff1-run` les écarts en coset par type dans `verdict.json`, et un code de
   retour distinct pour « écart du seul rejeu en coset » ; puis éprouver la règle révisée sur les pièces
   archivées de cette séance (TEST, en information) avant de la figer dans un nouveau registre.
3. La commande du registre pour NET*(E1) (`decodage.net_etoile_E1`) n'a pas `--neighbor-eq` alors que la
   clause (a) se juge avec l'égaliseur (D1) : l'aligner (§ 8). Et écrire d'avance d'où viennent les
   pertes jugées par (b) et (c) pour NET*(E1) : décodage du verdict pour un code affiché, ou rejeu en
   coset de la même prise (D-k7 dit « lu sur la MÊME prise E1 par le rejeu en coset ») ; cette séance
   donne 52,5 % / 19,1 %, 52,5 % / 4,5 % ou 44,0 % / 4,5 % selon la lecture (§ 8).

## 8. NET*(E1) et coût au plus fort S

Commande du registre (`decodage.net_etoile_E1`), lancée le 2026-12-07 avec le `ff1-labreplay.exe` gelé,
sur GC-E1 puis GA-E1, une à la fois, sortie hors dépôt : `ff1-run --capture <prise E1> --file <fichier>
--txlog <prise>/tx_log.jsonl --out <d> --codes tous` (REJEU ; codes de retour 0 et 0 ; 122,5 s et
134,6 s). Elle rejoue en coset tous les codes sur les états de 2 px, SANS égaliseur (la commande du
registre n'a pas l'option). Sources : `data/net_etoile/<prise>/blocks.csv`, `summary.txt` ;
`data/calculs/calculs_rapport.json → net_etoile`.

| Code (R) | GC-E1 : blocs perdus en coset, sans égaliseur | Borne CP95 | R / GMI avec égaliseur (min. des types 2 px) | R / GMI sans égaliseur | GA-E1 : perdus en coset | Borne CP95 | R / GMI avec égaliseur | R / GMI sans égaliseur |
|---|---|---|---|---|---|---|---|---|
| 0 (1/3) | 0 / 9 686 | 0,0003 | 0,361 | 0,421 | 0 / 15 138 | 0,0002 | 0,360 | 0,410 |
| 1 (1/2) | 0 / 11 022 | 0,0003 | 0,542 | 0,632 | 0 / 17 226 | 0,0002 | 0,540 | 0,616 |
| 2 (4/7) | 0 / 10 020 | 0,0003 | 0,619 | 0,722 | 1 / 15 660 | 0,0003 | 0,617 | 0,704 |
| 3 (2/3) | 60 / 9 853 (0,61 %) | 0,0075 | 0,722 | **0,842 > 0,80** | 366 / 15 399 (2,38 %) | **0,0259 > 0,02** | 0,719 | **0,821 > 0,80** |
| 4 (3/4) | 2 404 / 11 022 (21,81 %) | 0,2247 | **0,812 > 0,80** | 0,947 | 4 161 / 17 226 (24,16 %) | 0,2470 | **0,809 > 0,80** | 0,923 |
| 5 (4/5) | 10 187 / 10 187 (100 %) | 1,0000 | 0,867 | 1,010 | 15 401 / 15 921 (96,73 %) | 0,9696 | 0,863 | 0,985 |
| 6 (5/6) | 9 185 / 9 185 (100 %) | 1,0000 | 0,903 | 1,053 | 14 355 / 14 355 (100 %) | 1,0000 | 0,899 | 1,026 |

Borne CP95 : borne haute unilatérale de Clopper-Pearson à 95 % (fonction `cp_haute` du bilan gelé) ; toutes
les images de GC-E1 et GA-E1 voient les quatre marqueurs (§ 9), donc tous les blocs comptent pour (c).
GMI avec égaliseur des types 2 px (chaîne du verdict, `ff1run_eq`) : GC-E1 0,9232 et 0,9237 ; GA-E1 0,9298
et 0,9268. GMI du rejeu `--codes tous` (sans égaliseur, `gmi.csv`) : 0,7917 et 0,8122. NET D5 plein temps
d'un code de 2 px = valeur par état et par seconde × cadence d'états mesurée de la prise E1 (20,017 et
19,949 états/s) : code 3 80,067 Kio par état, code 2 67,819 (CALCUL tiré des NET D5 de `c2:3` et `c2:2` du
bilan ; `calculs_rapport.json → net_etoile → NET_plein_par_etat_s_kio`).

La règle gelée dit « NET*(E1) = NET D5 plein temps du meilleur code de 2 px admis à E1, lu sur la MÊME
prise E1 par le rejeu en coset » (D-k7), sans dire d'où viennent la GMI de la clause (a) ni les pertes
des clauses (b) et (c). Trois lectures en sortent ; aucune n'est cachée, et la règle ne tranche pas
laquelle fait foi (proposition au § 7, point 3). D(E1) est dans les trois celui de la variante du verdict
(760,8 et 1 291,8 Kio/s). CALCUL, `calculs_rapport.json → net_etoile → lectures` :

| Lecture | Clause (a) | Pertes pour (b) et (c) | G-C : meilleur code, NET*(E1), S | G-A : meilleur code, NET*(E1), S |
|---|---|---|---|---|
| **retenue** (celle du bilan) | GMI avec égaliseur (D1) | décodage du verdict pour un code affiché (`c2:3` : 0 % aux deux E1), rejeu en coset sinon | code 3, 1 602,7 Kio/s, **S = 52,5 %** | code 3, 1 597,2 Kio/s, **S = 19,1 %** |
| « pertes du rejeu en coset » | GMI avec égaliseur (D1) | rejeu en coset de la commande du registre | code 3 (borne 0,0075), 1 602,7 Kio/s, **S = 52,5 %** | code 3 refusé par (c) (366 / 15 399, borne 0,0259 > 0,02) ; code 2, 1 352,9 Kio/s, **S = 4,5 %** |
| « rejeu sans égaliseur » | GMI du rejeu `--codes tous` (commande du registre) | même rejeu en coset | code 3 refusé par (a) (0,842) ; code 2, 1 357,5 Kio/s, **S = 44,0 %** | code 3 refusé par (a) (0,821) et par (c) ; code 2, 1 352,9 Kio/s, **S = 4,5 %** |

Calculs : G-C, S = 1 − 760,8 / 1 602,7 = 52,5 % ou 1 − 760,8 / 1 357,5 = 44,0 % ; G-A, S = 1 − 1 291,8 /
1 597,2 = 19,1 % ou 1 − 1 291,8 / 1 352,9 = 4,5 %. Les codes 4 à 6 ne passent dans aucune lecture (clause
(a), et plus de 20 % de pertes en coset). Prédiction de S (registre : 52,5 % et 19,1 %) : **tenue** dans la
lecture retenue ; dans la lecture « pertes du rejeu en coset », tenue pour G-C et **démentie** pour G-A ;
**démentie** pour les deux dans la lecture « rejeu sans égaliseur ». Le S de la conclusion imposée de G-C
est écrit avec ses lectures (§ 4).

## 9. Géométrie des prises (tenue à la main)

Échelle mesurée par le front de `fast-decode` sur chaque image verrouillée (colonne `echelle` de
`dec_eq/rapport/images.csv`), en éq. 4K (× 3840 / largeur), avec les définitions de `geometrie.py` de C0
(médiane ; début et fin = moyenne à ± 0,25 s). Le script figé `<séance>/gel-ec2a81c/geometrie/geometrie.py`
n'a pas été lancé tel quel : il est écrit pour C0 (liste d'étapes et chemins de décodage en dur) ; ses
définitions ont été appliquées par `data/scripts/releves.py` (CALCUL sur MESURE). **Vitesse du centre :
NOT RUN** (elle demande les bords de l'écran mesurés par `bords.py` sur `luma.raw`, soit environ 19 Gio de
bruts à relire). Sources : `data/calculs/geometrie_prises.csv`, `cadrages.csv`.

| Prise | Images verrouillées, à 4 marqueurs | Échelle médiane éq. 4K | 5e à 95e centile | Min. à max. | Début → fin (dérive) | Médianes par seconde | Dernier cadrage |
|---|---|---|---|---|---|---|---|
| GC-E4 | 1 742 / 1 742, 1 742 | 0,9435 | 0,9423 à 0,9447 | 0,9417 à 0,9465 | 0,9450 → 0,9439 (−0,11 %) | 0,9420 à 0,9456 | 0,9468 |
| GC-E1 | 572 / 572, 572 | 0,9372 | 0,9359 à 0,9384 | 0,9352 à 0,9389 | 0,9379 → 0,9354 (−0,26 %) | 0,9356 à 0,9383 | 0,9444 |
| GC-E3 | 1 742 / 1 742, 1 742 | 0,9450 | 0,9438 à 0,9470 | 0,9428 à 0,9482 | 0,9444 → 0,9461 (+0,18 %) | 0,9435 à 0,9470 | 0,9644 |
| GC-E5p | 1 742 / 1 742, 1 742 | 0,9600 | 0,9582 à 0,9624 | 0,9564 à 0,9636 | 0,9583 → 0,9610 (+0,28 %) | 0,9576 à 0,9630 | 0,9588 |
| GC-E5 | 1 742 / 1 742, 1 742 | 0,4923 | 0,4899 à 0,4941 | 0,4890 à 0,4947 | 0,4897 → 0,4915 (+0,36 %) | 0,4893 à 0,4941 | 0,4758 |
| GC-E2 | 602 / 602, 602 | 0,9429 | 0,9417 à 0,9462 | 0,9412 à 0,9494 | 0,9485 → 0,9445 (−0,42 %) | 0,9419 à 0,9480 | 0,9485 |
| GA-E1 | 392 / 392, 392 | 0,9565 | 0,9536 à 0,9593 | 0,9528 à 0,9612 | 0,9555 → 0,9597 (+0,44 %) | 0,9546 à 0,9594 | 0,9577 |
| GA-E3 | 1 622 / 1 622, 1 622 | 0,9704 | 0,9672 à 0,9740 | 0,9648 à 0,9764 | 0,9754 → 0,9721 (−0,33 %) | 0,9662 à 0,9752 | 0,9539 |

Toutes les images de toutes les prises sont verrouillées et voient les quatre marqueurs. À la main,
l'échelle varie peu pendant une prise (5e à 95e centile dans ± 0,4 % de la médiane, dérive ≤ 0,44 %),
mais la médiane de la prise s'écarte de l'échelle du dernier cadrage de −2,0 % (GC-E3) à +1,7 % (GA-E3)
pour les prises de près, et de +3,5 % pour GC-E5 (CALCUL sur `geometrie_prises.csv` et `cadrages.csv`) :
entre le cadrage et la prise, la main bouge. Six des sept prises de près ont leur médiane dans la fenêtre 0,93 à 0,97 ; GA-E3 la dépasse
de peu (0,9704) ; GC-E5, à double distance, est au-dessus de sa fenêtre (0,4923 pour 0,465 à 0,485). Ces
écarts ne changent rien au critère (la fenêtre est une consigne de cadrage ; la prédiction s'applique à
l'échelle mesurée, R-4). Clause de retrait de D-k4 (GMI avec égaliseur < 0,8333 sur une prise E1 sans
incident de cadrage) : non déclenchée (minimum des types de 2 px : 0,9232 pour GC-E1, 0,9268 pour GA-E1).

## 10. Limites

- **Une seule séance, une seule prise par récepteur** : aucune répétition, aucune dispersion entre
  prises, aucune statistique de répétabilité ; « G répliqué » non jugé.
- **Un seul appareil** (Galaxy S24+) dans plusieurs modes de capture, filmés l'un après l'autre : ce
  n'est PAS l'expérience à deux récepteurs physiques de `research/reports/DEUX_RECEPTEURS_protocole.md`.
  Au regard de la directive du 2026-12-05, point G (« deux récepteurs de capacités différentes »), et de
  l'arbitrage du 2026-12-06, § 7 (deux appareils distincts et hétérogènes, simultanés, durée complète de
  reconstruction, interruption et reprise sur au moins un récepteur), cette séance prouve seulement, au
  sens de la Rév. e : qu'une émission FF1-H continue, fixée d'avance et sans retour, porte de quoi
  reconstruire le fichier pour un même capteur filmé en 3840 × 2160 et en 1920 × 1080 (et aussi, en G-C,
  en 2560 × 1440, 1280 × 720 et 640 × 360 de près) ; en 1920 × 1080, y compris sans le type le plus dense
  (point 5). Elle ne prouve
  pas que deux appareils différents reconstruisent, ni une réception simultanée, ni qu'un capteur moins
  bon, compressé ou à cadence irrégulière lit le type robuste, ni la réception en temps réel, ni la
  reprise d'un récepteur interrompu. Deux modes du même appareil comptent pour un seul récepteur
  physique (protocole, § 1.4).
- **Décodage hors ligne**, sur PC, après la séance : les durées de reconstruction sont des temps capteur
  jusqu'au fichier complet, pas des durées de réception sur l'appareil ; rien ici n'est une réception
  temps réel.
- **Débits.** D(r), P et S sont des CALCULS (NET D5 des types admis, à la cadence d'états mesurée),
  conditionnés à des admissions mesurées ; les seuls débits mesurés sont les débits de fichier hors
  ligne. Un NET D5 plein temps (par exemple 1 601,3 Kio/s pour `c2:3`) est un débit d'émission, pas un
  débit de réception.
- G-C ne porte que deux chunks : la reconstruction par fragments n'y est exercée qu'au minimum.
- Les prédictions croisées (E4, E5', E5 de G-C ; E3 de G-A) reposent sur une HYPOTHÈSE d'interpolation
  hors du domaine des points de même cellule.
- La clause (a) n'a pas pu juger E3, ni dans G-C ni dans G-A (§ 7) : la plage du verdict est fixée par
  cette non-recevabilité. Que celle-ci soit sans lien avec le canal des types `c4:3`, `c8:0` et `c2:0` est
  une lecture appuyée par le § 7, non démontrée selon la règle gelée.
- NET*(E1) et S dépendent d'une lecture que la règle gelée ne fixe pas (§ 8) : S tenu dans la lecture
  retenue, démenti dans deux autres.

## 11. Suites proposées

1. Réviser la recevabilité de la clause (a) et l'outil `ff1-run` comme au § 7 (proposition du
   2026-12-07), l'éprouver sur les pièces de `data/` (TEST), puis la figer dans un NOUVEAU registre, daté,
   avant toute nouvelle capture ; aligner la commande de NET*(E1) sur D1 et écrire d'avance quelle
   lecture de NET*(E1) et de S fait foi (§ 8).
2. Filmer « G répliqué » : seconde émission G-C et G-A, déclarée, mêmes modes (groupes 5, 7 et 8 du
   plan), sous ce nouveau registre.
3. Étudier l'écart entre E5' et E5 à échelle de mode égale (mise au point, mode 720p, distance) par des
   prises dédiées, avant de réutiliser l'équivalence distance / mode.
4. Verser les GMI avec égaliseur mesurées ici (E2 à 1,257 px, E4 à 1,258 px) comme points de la fonction
   de prédiction d'un registre futur, par révision datée (sans toucher au registre figé de G).
5. Mener l'expérience à deux récepteurs physiques simultanés de `DEUX_RECEPTEURS_protocole.md`
   (directive du 2026-12-05, point G ; arbitrage du 2026-12-06, § 7) : c'est elle, et non cette séance, qui
   répond à la validation décisive.
6. Calculer la vitesse du centre des prises (`bords.py` sur les bruts) quand la place et la mémoire le
   permettent.

**Note du 2026-12-07, postérieure aux mesures.** Deux enquêtes ont suivi la séance, avec relecture
adverse. `research/reports/G_enquete_coset.md` établit (DIAGNOSTIC) la cause de l'écart du rejeu en coset
des points 1 et 2 du § 7 (règle d'égalité du décodeur entier non symétrique sous la translation au mot
nul) et propose des correctifs de `ff1-run` et une règle de recevabilité par type, non appliqués et à
décider par le propriétaire ; `research/reports/G_enquete_double_distance.md` établit le mécanisme de
l'échec de GC-E5 côté décodeur (rangées effacées au contrôle de pureté des règles), ses causes physiques
restant des HYPOTHÈSES (pièces : `research/reports/data/g_enquete_20261207/`). Le verdict de la séance ne
change pas.
Ajout du 2026-12-07 : l'étude de diagnostic `research/reports/G_etude_purete.md` (pièces :
`research/reports/data/g_etude_purete_20261207/`) mesure, sur 16 prises de G, B et C0, le coût et l'apport
d'un seuil de pureté abaissé de 0,95 à 0,70 (aucun coût net mesuré, un coût local sur GC-E3 et GA-E3).
Elle ne change pas le verdict de la séance.
