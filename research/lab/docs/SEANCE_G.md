# Séance G : outils et mode d'emploi (émission continue, cadrage sur le signal, prises à la main)

> Séance close. Ce document est laissé dans son état d'origine : ses commandes et ses chemins
> valent au commit `24c0d2f`, dernier commit avant le rangement du dépôt du 2026-12-17 (le labo
> et les rapports sont depuis sous `research/`). Pour les rejouer :
> `git worktree add <dossier> 24c0d2f`. Voir `research/README.md`, « Pièces figées ».

Date : 2026-12-06. Textes qui font foi : `docs/reports/ARCHITECTURES_plan.md`, révision après C0
(R-1 à R-8) ; ADR 0013, révision après C0 (D-k1 à D-k7, registre, critère de G) ; ADR 0012, révision
FF1-H et précisions du lot A5 ; `docs/reports/FF1_A5_types_meles.md` § 1.

Étiquettes : **TEST** (lancé sur ce PC contre les FAUX du dépôt), **CALCUL**, **NOT RUN**. Rien ici
n'est une mesure : aucun téléphone, aucune fenêtre plein écran, aucun adb réel n'a servi.

## 1. Ce que livre le lot outil (R-1.2, items (a) à (f))

| Item | Outil | Comportement |
|---|---|---|
| (a) émetteur continu | `lab/tools/seanceG/emission.py` (`start`, `etat`, `liste`, `stop`, `check`, `apres`, `couverture`) | une émission `vorqalux-tx send <fichier> --profile fast --program … --hold 6 --module 20 --loop --duration 6000 --display N --txlog … --report …` lancée UNE fois en processus DÉTACHÉ (powershell `Start-Process`, numéro de processus rendu par un fichier : la commande rend la main, l'émetteur lui survit), sous `<séance>/emissions/<id>/` ; arrêt propre par `taskkill` sans `/F` (WM_CLOSE, traité comme Échap par `apps/desktop/src/app.rs`), forcé (`/F /T`) au-delà de 20 s |
| (a) prise rattachée | `lab-run.sh --step <ff1h>` + `emission.py check / apres` | AVANT la capture (deux fois : refus précoce, puis juste avant la commande CAPTURE) et APRÈS : même émission (identifiant, processus = numéro ET instant de création, ligne start du journal inchangée, aucune ligne end), émetteur vivant ; sinon REFUS (29) avant, ÉCHEC (23) après ; `emission_avant.json`, `emission_prise.json`, `run.json → emission` (identité, SHA-256 du fichier, programme) ; portion du journal qui couvre la prise extraite dans `<étape>/tx_log.jsonl` (start, first_present, états de [début − 3 s ; fin + 3 s], marque `extrait`), contrôlée par `sessiontool.py txcheck` |
| (b) cadrage | `lab-run.sh --cadrage --step <ff1h>` + `seanceG/cadrage_g.py` | capture courte DANS LE MODE DE LA PRISE (12 images en 4K, 30 en 1440p, 46 en 1080p, 62 en 720p et 640 × 360), rapatriée et supprimée du téléphone aussitôt, échelle lue par le front du produit (`vorqalux fast-decode --types robust --threads 2` → `images.csv`), en éq. 4K (échelle × 3840 / largeur, comme `docs/reports/data/c0_calage/geometrie/geometrie.py`), taux d'images verrouillées et à 4 marqueurs, UNE consigne pour la main ; fenêtre 0,93 à 0,97 de près, 0,465 à 0,485 si l'étape est « double distance » (`--fenetre LO:HI` pour la changer) ; brut du cadrage effacé après lecture. Le cadrage sur mire (`--cadrage` sans étape ff1h) reste pour les autres séances |
| (c) distance | `lab-run.sh --distance-cm` | EXIGÉE pour une prise ff1h, consignée dans `run.json → distance_cm` et `distance_classe` (« de près » / « double », lue dans la description du plan) |
| (d) étape « programme » | `lab-run.sh`, plan `lab/campaigns/seanceG/plan_G.tsv` | colonne campaign `ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin`, le `+` devient la virgule de `--program` ; refus (29) sans émission vivante dont programme, tenue et fichier concordent |
| (e) 640 × 360 | `lab-run.sh --target-size`, `gen_campaigns.py` (volumes), `plan_g.py` | 640x360 admise ; le faux téléphone peut restreindre les tailles à celles annoncées par le S24+ (640 × 360 comprise) |
| (f) AE et cadence | `lab-run.sh`, `check_run.py` | toute rafale FF1 ou FF1-H refusée si la cadence de capture est inférieure à la cadence d'états (rafraîchissement / tenue : 20 états/s à la tenue 6) ; prise ff1h refusée si le plan n'est pas à 30 i/s sans durée d'image imposée ; `stats.json → resolved.ae_range` contrôlé après coup (ÉCHEC si ≠ `[30,30]`) |

Garde-fous gardés du chemin `--ff1` : HDR lu dans `vorqalux-tx displays` (refus 25, « Win + Alt +
B »), signe d'affichage exigé (ligne `first_present`, attendue 60 s : préparation du fichier),
version et SHA-256 du binaire consignés, compte à rebours avant la prise, garde-fou des 8 Gio non
rapatriés (27), avertissement de scintillement affiché et « go » exigé (`--go`, sinon rien n'est
lancé, code 3). Un seul émetteur sur l'écran : toute étape `--play` ou `--ff1` est refusée (29)
tant qu'une émission continue est vivante, et `emission.py start` refuse une seconde émission.

### Journal de vorqalux-tx pendant une émission continue (constaté dans le code)

`apps/desktop/src/fast_log.rs` : lignes `start` et `first_present` VIDÉES sur disque dès leur
écriture ; lignes `state` déposées dans un `BufWriter` de 64 Kio sans vidage, donc écrites par
paquets de 64 Kio (≈ 100 lignes de session mêlée, ≈ 5 s à 20 états/s) ; ligne `end` et vidage final
à l'arrêt propre seulement (un émetteur tué perd jusqu'à 64 Kio) ; taille bornée par
`--txlog-max-mb` (1 024 Mo par défaut, ≈ 47 Mo/h). Le journal est donc lisible PENDANT l'émission,
avec un retard d'au plus ≈ 5 s : chaque prise attend (au plus 30 s, `VQ_G_LOG_WAIT`) que la portion
qui la couvre soit sur disque, sans arrêter l'émetteur ; si le délai expire, le contrôle est refait
par `lab-run.sh --finish` (fonction `fin`). Les pièces ne dépendent pas de l'arrêt de l'émission ;
le bilan `--report` de l'émission, lui, n'existe qu'à son arrêt (`emissions/<id>/report.json`).

## 2. Conduite (une commande par appel, chacune autonome)

Fonctions : `lab/tools/seanceG/conduite_G.sh`. Chaque appel : `. <séance>/env_G.sh && <fonction>` ;
chaque fonction finit par une ligne « … ; code N » ; sorties masquées (série, adresses, comptes).

### 2.1 Préparation, sans l'utilisateur

**Séance réelle : `docs/reports/data/g_seance/preparer_seance_G.sh`**, et rien d'autre (mode d'emploi
`docs/reports/G_seance_mode_emploi.md` § 1, qui fait foi pour la conduite) : registre FIGÉ et vérifié,
outils, plan, bilan et géométrie FIGÉS dans `$S/gel-<commit>/`, binaires figés dans `$S/bin`
(`env_G.sh` les désigne : `VQ_TX`, `VQ_RX`, `VQ_LABREPLAY`), fichiers du registre et
`fichiers_sha256.txt` (comparés par `emission.py start` et `check`), `session.env`, écran, place
(exigée : 17,44 Gio pour la priorité 1, 21,37 pour ≤ 2, 41,65 pour tout, depuis la décision D4 du
2026-12-06 qui porte GC-E1 et GC-E1b à 19 s ; la préparation affiche ce qu'il reste à libérer). Les
cinq décisions du registre (D1 à D5) sont tranchées : mode d'emploi § 8.

Préparation à la main ci-dessous : **ESSAIS SEULEMENT** (séance factice, outils du dépôt, binaires de
`.target`, registre non vérifié) ; jamais pour la séance G (relecture du lot G0) :

```sh
cd /d/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh
S=D:/dev/VORQALUX/work/lab/essaiG-AAAAMMJJ           # dossier d'ESSAI (hors dépôt)
mkdir -p $S                                          # y copier gC_512k.bin, gA_12m.bin, fichiers_sha256.txt
python -I -X utf8 lab/tools/seanceG/plan_g.py --check
. lab/tools/seanceG/conduite_G.sh && preparer_seance $S 32       # distance de près visée, en cm
bash lab/tools/lab-run.sh --session $S --set SERIAL=<série> --set EXPOSURE_US=8000 --set ISO=110 --set DISPLAY_A=0
```

Pose de séance : celle de C0 par défaut ; l'étape `A-reglage` du plan (mire) ne se fait qu'AVANT
toute émission.

### 2.2 Avec l'utilisateur (liste exacte, préfixe `. $S/env_G.sh && ` omis)

```text
emission_demarrer GC              # code 3 : prévenir (plein écran, scintillement, voix), demander le « go »
emission_demarrer GC go           # après le « go » ; l'écran est alors COUVERT : plus de question écrite
emission_etat                     # « VIVANTE … ligne start intacte ; code 0 »
# groupe 1
dire "Prise G C E 4 : téléphone en paysage, à 32 centimètres, l'écran entier dans l'image."
cadrer GC-E4                      # répéter jusqu'à « CONSIGNE : bon » (consigne DITE par le PC)
cap GC-E4                         # dit « Ne bougez plus », puis « Fini »
cadrer GC-E1
cap GC-E1                         # 19 s (décision D4 du 2026-12-06, plan R-9)
fin                               # en arrière-plan ; ATTENDRE sa dernière ligne avant toute autre commande
reste GC-E4 GC-E1
# groupe 2 (omis si moins de 60 min annoncées, sauf GC-E3 : règle d'omission de R-2)
cadrer GC-E3
cap GC-E3
cadrer GC-E5p
cap GC-E5p
cadrer GC-E5                      # double distance (consigne calculée sur 2 × la distance de près)
cap GC-E5
fin
reste GC-E3 GC-E5p GC-E5
# groupe 3 (GC-E6, priorité 3 : seulement si au moins 108 min annoncées ; R-7 : G-A avant toute priorité 3)
cadrer GC-E2
cap GC-E2
cadrer GC-E5                      # GC-E6 : cadrage par GC-E5 (même distance double ; à 0,079 éq. 4K le front ne verrouille pas)
cap GC-E6
fin
reste GC-E2 GC-E6
emission_arreter
# groupe 4
emission_demarrer GA              # code 3 : « go »
emission_demarrer GA go
cadrer GA-E1
cap GA-E1
cadrer GA-E3
cap GA-E3
cadrer GA-E4
cap GA-E4
fin
reste GA-E1 GA-E3 GA-E4
emission_arreter
# groupes 5, 7, 8 (seconde émission, priorité 3) : emission_demarrer GA|GC go, puis cadrer / cap des
# étapes « b » (GA-E1b, GA-E3b ; GC-E1b, GC-E3b ; GC-E4b), fin, reste, emission_arreter
# groupe 6 (témoin FF1, émission continue ARRÊTÉE) :
bash "$R" --step GT-r3 --ff1 "$VQLAB_SESSION/gA_12m.bin" --distance-cm 32 --defer-pull --countdown 3
bash "$R" --step GT-t0 --ff1 "$VQLAB_SESSION/gA_12m.bin" --distance-cm 32 --defer-pull --countdown 3
fin
# à tout moment
a_refaire                         # puis : cadrer <étape> ; cap <étape> --suffix bis (une fois)
groupe <n>
etat_seance
emission_etat                     # rebouclage des ESI, arrêt automatique (--duration 6000 s) : alerte à 10 min
dire "<phrase>"                   # consigne dite par le PC (VQ_G_VOIX=1, défaut d'env_G.sh)
```

Codes : `cap` 0 fait, 23 émetteur en défaut pendant la prise (ÉCHEC, reprise « -bis » ; nouvelle
émission déclarée si elle est morte, et l'autre mode du critère de G refilmé dans celle-ci), 27
garde-fou des 8 Gio (`fin` d'abord), 29 émission absente, morte ou différente du plan (rien de
filmé), 30 une autre commande pilote le téléphone (`fin` en cours : attendre), 20 téléphone pas prêt
(rien de filmé : la même cap) OU capture « À VÉRIFIER » (la dernière ligne le dit : `fin`, puis
`reste`, puis `cap X --suffix bis` si À REPRENDRE ; jamais la même cap), 1 dossier de la prise déjà
présent (`reste X`) ; `cadrer` 0 bon, 28 à corriger, 1 non mesuré, 30 attendre ; `fin` 0 rapatriement
terminé (SANS déchargement : la machine de calcul attend le départ de l'utilisateur, R-4 ; prises
« À REFAIRE » listées : contrôle en ÉCHEC ou étape close SANS JEU), 1 étapes non terminées (relancer
`fin`), 30 un autre `fin` tourne encore (attendre). `reste` ne compte comme filmée qu'une rafale
constatée (ou un jeu rapatrié vérifié), dans `<étape>` ou une reprise `<étape>-bis`.

Relecture du lot G0 (outils) : verrou de séance dans `lab-run.sh` (code 30 ; un rapatriement de `fin`
ne court jamais sous un cadrage ou une prise) ; prise « à vérifier » jugée A POSTERIORI pour la
continuité de l'émission par `--finish` (`emission.py apres --differe`) ; écran à 120 Hz exigé
(`refresh_hz_exact` de `vorqalux-tx displays`) et cadence d'états de la ligne `start` contrôlée au
lancement (code 25), cadence mesurée à 5 % de la nominale au contrôle (`check_run.py`) ; fichier émis
comparé au registre (`fichiers_sha256.txt`) ; verrou de lancement (`.emission-lancement`) et pointeur
`emission_courante` écrit avant le lancement ; `emission_etat` rend 1 pour un journal réécrit ou clos ;
`emission_arreter` rend 0 pour une émission arrêtée seule (`--duration`) ; `env_G.sh` écrit avec
`printf %q` et relu ; consignes dites à voix haute (`dire`, `VQ_G_VOIX`).

## 3. Coût d'un cadrage par mode (CALCUL, `plan_g.py --couts`)

Débits de rapatriement MESURÉS en C0 (9,0 à 20,6 Mio/s) ; surcoût fixe ESTIMÉ à 12 s sur le cadrage
de C0 (33 s de bout en bout pour 32 images 1080p, dont 9 s d'émetteur lab-tx et 7,1 s de
rapatriement) ; lecture du front ESTIMÉE (non mesurée sur ce PC pendant une émission).

| Mode | Images | Capture | Volume | Rapatriement | Total estimé |
|---|---|---|---|---|---|
| 640 × 360 | 62 | 2,07 s | 13,6 Mio | 0,7 à 1,5 s | 18 à 19 s |
| 1280 × 720 | 62 | 2,07 s | 54,5 Mio | 2,6 à 6,1 s | 21 à 24 s |
| 1920 × 1080 | 46 | 1,53 s | 91,0 Mio | 4,4 à 10,1 s | 23 à 28 s |
| 2560 × 1440 | 30 | 1,00 s | 105,5 Mio | 5,1 à 11,7 s | 24 à 30 s |
| 3840 × 2160 | 12 | 0,40 s | 94,9 Mio | 4,6 à 10,5 s | 22 à 28 s |

## 4. Ce qui ne peut être vérifié que sur le vrai matériel (NOT RUN)

- Lancement du VRAI `vorqalux-tx.exe` par `Start-Process` (fenêtre plein écran visible, au premier
  plan, sorties redirigées dans des fichiers) : la doublure est un script ; aucune fenêtre ouverte.
- Arrêt propre du vrai émetteur par `taskkill` sans `/F` (WM_CLOSE → CloseRequested → ligne end) :
  lu dans le code, jamais exercé ; la doublure s'arrête par un fichier (`VQ_G_CLOSE_FILE`).
- Rythme réel de vidage du journal (paquets de 64 Kio) pendant une émission fenêtrée longue.
- Lecture de l'échelle par le front du produit sur une capture FF1-H courte à la main (et coût de
  `fast-decode --types robust --threads 2` pendant que le PC émet : risque d'états prolongés,
  visibles dans le journal de la prise suivante).
- Plage AE résolue `[30,30]` par l'application en 640 × 360, 720p, 1440p, 4K (constatée en 1080p
  dans C0, `stats.json`) ; capture 640 × 360 par l'application réelle.
- Durées réelles des cadrages et des prises (fautes de mesure : faux téléphone, adb simulé lent).
- Synthèse vocale (`dire`) pendant le plein écran : voix « Microsoft Hortense » présente sur ce PC
  (liste lue sans rien dire) ; audibilité et effet sur le premier plan de l'émetteur : NOT RUN.
- Toute la séance G.

## 5. Tests (TEST, contre les faux)

`python -I -B -X utf8 lab/tools/test_seance.py` : T15 (séance factice complète, chronométrée), T16
(émetteur mort pendant une prise, relancé entre deux prises hors des outils puis déclaré, programme
du plan différent, émetteur unique, garde-fou des 8 Gio, cadence de 15 i/s, plage AE, cadrage hors
fenêtre et marqueur coupé, 640 × 360, « go », HDR, masque), T17 (plan, extraction du journal
continu, `env_G.sh` à chemin avec espace), T18 (relecture du lot G0 : prise sans jeu reprise en
« -bis », prise « à vérifier » jugée a posteriori, verrou de séance, écran à 60 Hz et voix, journal
réécrit, fichier ≠ registre, arrêt après `--duration`, double lancement), T19 (analyse d'après la
séance : reprise « -bis », registre ; décisions du 2026-12-06 : contiguïté par rang, E5' et E5 de même
rang, P en lecture retenue et en lecture stricte, clause (a) sur la GMI avec égaliseur et « non
jugeable (a) » sans elle, GC-E1 à 19 s ; relecture du lot G0-bis : GMI non recevable si
`ff1run_eq/verdict.json` n'atteste pas la chaîne du verdict, code 4 compris, récepteurs filmés sans
prise valide comptés comme ne comptant pas, E1 absent ou en ÉCHEC, E4 refusé, contiguïté du bilan
équivalente à celle du registre, conclusion à deux lectures, textes R-9 et Rév. j dans l'empreinte).
Doublures : `fakephone/fake_vorqalux_tx.py`
(`--program`, compteur initial tiré au hasard, `FAKE_VQTX_CLOSEFILE` arrêt propre,
`FAKE_VQTX_CRASHFILE` mort, `FAKE_VQTX_HZ` rafraîchissement), `fake_phone.py`
(`announced_sizes`, `ae_range`, `touch_on_capture`, `stats.json → resolved`), `fake_vorqalux.py`
(`FAKE_RX_IMAGES` : `images.csv` fabriqué).
