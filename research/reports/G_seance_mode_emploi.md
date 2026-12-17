# Séance G : mode d'emploi (à suivre même sans aucun contexte)

> Séance close. Ce document est laissé dans son état d'origine : ses commandes et ses chemins
> valent au commit `24c0d2f`, dernier commit avant le rangement du dépôt du 2026-12-17 (le labo
> et les rapports sont depuis sous `research/`). Pour les rejouer :
> `git worktree add <dossier> 24c0d2f`. Voir `research/README.md`, « Pièces figées ».

Objet : filmer À LA MAIN, sur UNE émission continue par programme, l'échelle de récepteurs du registre
(un signal FF1-H, des récepteurs de capacités différentes, sans retour ni changement de programme).
Textes qui font foi : `docs/reports/ARCHITECTURES_plan.md` (révision après C0, R-1 à R-8), ADR 0013
(révision après C0, D-k1 à D-k7, Rév. d et e), ADR 0012 (révision FF1-H, précisions du lot A5),
`docs/reports/FF1_A5_types_meles.md` § 1. Outils : `lab/docs/SEANCE_G.md` (ce mode d'emploi fait foi
pour la conduite). Rien ici n'est une mesure. Corrections après relecture : § 7. Décisions du
2026-12-06 (D1 à D5, tranchées avant le gel : `ARCHITECTURES_plan.md` R-9, ADR 0013 Rév. j) : § 8.
Corrections après la relecture adverse du lot G0-bis : § 9.

## 0. Règles (toujours)

- Le téléphone (Galaxy S24+) est TENU À LA MAIN, en PAYSAGE ; aucun support. Protocole UNIDIRECTIONNEL :
  adb, journaux et `ssh` ne sont qu'un banc de mesure.
- AVANT TOUT PLEIN ÉCRAN (chaque `emission_demarrer … go`, chaque prise témoin `--ff1`) : dire la phrase
  du § 2 et ATTENDRE le « go » écrit de l'utilisateur. Sans « go », rien.
- PENDANT UNE ÉMISSION, l'écran (le seul branché) est entièrement couvert par l'émetteur, toujours au
  premier plan, qui prend le clavier : l'utilisateur ne voit NI la conversation NI le terminal et ne
  peut pas écrire (ses frappes iraient à l'émetteur ; Échap l'arrête). Aucune question écrite pendant
  une émission. Les consignes lui sont DITES par le PC : `cadrer`, `cap` et `fin` parlent d'eux-mêmes
  (`VQ_G_VOIX=1`, défaut d'`env_G.sh`) ; toute autre phrase : `dire "<phrase>"`.
- Une commande par appel Bash, au premier plan (10 min au plus) ; `fin` et `decoder.sh` en arrière-plan.
  Après un `fin` lancé en arrière-plan, ATTENDRE sa notification (dernière ligne « fin : … ; code N »)
  avant TOUTE autre commande (`reste`, `cadrer`, `cap`, `fin`) ; si l'appel a été coupé, attendre la fin
  du processus. Le verrou de séance refuse sinon (code 30 : attendre, puis la même commande).
- Chaque appel : `. $S/env_G.sh && <fonction>` ; la DERNIÈRE ligne finit par « ; code N ». `$S` =
  chemin ÉCRIT EN TOUTES LETTRES du dossier de séance (aucune variable ne survit d'un appel à l'autre).
- INTERDIT : relancer ou toucher l'émetteur entre deux prises d'une émission (critère de G, point 1) ;
  décoder pendant une émission (seule la lecture d'échelle de `cadrer` tourne) ; `--offload` pendant
  la séance ; `git add -A` ; copier dans le dépôt `run.json`, `finish.json`, `pull.json`,
  `commands.log`, `session.env` (numéro de série), une capture ou une image ; filmer FF1-H avant le
  commit du registre FIGÉ (D-k3).

## 1. Préalables, sans l'utilisateur

1. Les cinq DÉCISIONS du registre sont TRANCHÉES (2026-12-06, D1 à D5, § 8) et écrites dans
   `DECISIONS` de `docs/reports/data/g_seance/geler_registre_G.py` (choix, date, raison, application) ;
   `--figer` ne refuse plus pour une décision ouverte (le garde reste : une décision remise à `None`
   le ferait refuser). Le plan (`plan_G.tsv`, GC-E1 à 19 s), le bilan, `analyse_G.py` et les tests sont
   déjà à jour (lot G0-bis). Prérequis : l'option `--neighbor-eq` de `ff1-labreplay ff1-run` (lot
   parallèle, D1) est committée ; sans elle, la clause (a) n'est jamais jugeable et AUCUN type n'est
   admis par D-k2.
2. Étapes de préparation, dans cet ordre (une commande par appel ; `-j 4` ; jamais `git add -A`) :
   (a) committer le code du lot G0-bis ET celui de l'option `--neighbor-eq` par chemins précis (le
   registre provisoire compris) ; (b) reconstruire les TROIS binaires depuis ce commit ; (c) supprimer
   le `Cargo.lock` de labreplay ; (d) `git status` vide sous les chemins suivis ; (e) `--figer` ;
   (f) committer `registre_G.json` SEUL ; (g) `--verifier` (code 0 exigé) ; (h) préparer la séance :

Chaque appel Bash part d'un environnement neuf : la chaîne d'outils (hors PATH) n'est chargée que par
`source tools/env.sh`, à répéter DANS chaque appel qui lance `cargo` (préfixe ci-dessous).

**Avertissement daté du 2026-12-09 (MIG-1b), ajouté sans réécrire ce mode d'emploi** : le paquet de
l'émetteur s'appelle désormais `vorqalux-desktop` (binaire toujours `vorqalux-tx.exe`). L'étape (b)
doit construire `-p vorqalux -p vorqalux-desktop` : `-p vorqalux-tx` désigne la façade d'émission,
ne reconstruit plus l'exécutable de l'émetteur et laisse l'ancien binaire en place, sans message.

```sh
cd /d/dev/VORQALUX/VORQALUX_V3 && git status --short -- Cargo.toml Cargo.lock crates apps/cli apps/desktop lab/tools lab/campaigns/seanceG docs/reports/data/architectures_plan/apres_c0_registre.py docs/reports/data/g_seance tools/ff1h_croise_bilan.py docs/reports/data/c0_calage/geometrie   # chemins de SUIVIS (geler_registre_G.py) : vide, sinon committer (a)
# (b) binaires construits depuis CE commit (une commande par appel, chacune avec son source) :
cd /d/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh && cargo build --release --offline -j 4 -p vorqalux -p vorqalux-tx
cd /d/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay cargo build --release --offline -j 4 --manifest-path crates/fast/labreplay/Cargo.toml
cd /d/dev/VORQALUX/VORQALUX_V3 && rm -f crates/fast/labreplay/Cargo.lock      # (c) créé par la construction ci-dessus, ni suivi ni ignoré : --figer le verrait
D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe ff1-run --neighbor-eq 2>&1 | head -1   # lire « erreur : --capture, --file et --out exigés … » (option présente) ; « option inconnue --neighbor-eq » : ARRÊTER (D1) ; --figer le sonde aussi
cd /d/dev/VORQALUX/VORQALUX_V3 && git status --short                          # (d) rien sous les chemins suivis (sinon --figer rend 1)
python -I -B -X utf8 docs/reports/data/g_seance/geler_registre_G.py --fichiers D:/dev/VORQALUX/work/g0/fichiers_G --figer   # (e) « statut FIGÉ ; code 0 »
git add docs/reports/data/g_seance/registre_G.json && git commit -m "Séance G : registre figé"   # (f) seul fichier
python -I -B -X utf8 docs/reports/data/g_seance/geler_registre_G.py --verifier                # (g) code 0 exigé
S=D:/dev/VORQALUX/work/lab/seanceG-$(date +%Y%m%d)                                            # SANS espace
bash docs/reports/data/g_seance/preparer_seance_G.sh --seance $S --distance-cm 32 \
     --reglages-de D:/dev/VORQALUX/work/lab/seanceC0-20261205/session.env                     # (h)
```

`--figer` rend 1 (« arbre modifié … committer d'abord ») tant qu'un fichier suivi est modifié ou
nouveau (dont le `Cargo.lock` de labreplay) ; il contrôle aussi le plan contre R-5 révisé par R-9
(GC-E1 à 19 s), la place exigée (17,44 / 21,37 / 41,65 Gio), les rangs (E5' et E5 de même rang), les
décisions, et que le `ff1-labreplay.exe` gelé accepte `ff1-run --neighbor-eq` (sonde, TEST : sinon
écart « ff1-labreplay gelé sans --neighbor-eq (D1) », code 1) ; il inscrit le SHA-256 du texte de R-9
et de la Rév. j de l'ADR 0013 (`textes_empreintes`), que `--verifier` recalcule.

`preparer_seance_G.sh` (≈ 10 s, TEST) : registre FIGÉ et vérifié ; outils, plan, bilan
(`tools/ff1h_croise_bilan.py`) et géométrie (`docs/reports/data/c0_calage/geometrie/`) figés dans
`$S/gel-<commit>/` ; binaires dans `$S/bin` (SHA-256 = registre) ; `gA_12m.bin`, `gC_512k.bin` et
`fichiers_sha256.txt` (l'émission refuse un fichier dont le SHA-256 diffère, code 2) ; `env_G.sh`
(valeurs entre guillemets, relu) ; `session.env` (série reprise sans l'afficher, pose de C0, écran A =
0) ; écran et HDR lus SANS fenêtre ; place libre. Codes : 0 prêt ; 3 registre non FIGÉ, écart ou arbre
modifié (lire, corriger, relancer) ; 4 place insuffisante pour la priorité 1. Place exigée (R-1.4
révisé par R-9, D4) : priorité 1 **17,44 Gio**, ≤ 2 **21,37 Gio**, tout **41,65 Gio** ; la préparation
affiche aussi ce qu'il reste à libérer pour chaque niveau.

**Place sur D: et ce qu'il faut libérer AVANT la séance** (relevé du 2026-12-06, `df -Pk /d` :
18,1 Gio libres, « environ 19 Go » décimaux ; la relire le jour même) :

| Niveau | Place exigée | À libérer (relevé du 2026-12-06) |
|---|---|---|
| priorité 1 | 17,44 Gio | rien, mais 0,7 Gio de marge seulement : toute construction ou tout essai écrit sur D: d'ici la séance peut la faire tomber |
| priorité ≤ 2 | 21,37 Gio | au moins 3,3 Gio |
| tout | 41,65 Gio | au moins 23,6 Gio |

À libérer = place exigée − place libre relevée le jour même. Libérer = déplacer des bruts de séances
anciennes de D: vers E: (copie vérifiée par SHA-256), avec l'accord écrit de l'utilisateur ; rien n'est
effacé sans cet accord. Sans place pour la priorité ≤ 2, la séance se limite à la priorité 1 (le dire
au début, comme la règle d'omission du § 4).

Le jour J, avant d'appeler l'utilisateur : `touch D:/dev/VORQALUX/work/wf/PAUSE_SEANCE` (aucun cargo ni
workflow pendant la séance) ; session Windows OUVERTE (verrouillée, le PC est 6 à 8 fois plus lent) ;
PC SUR SECTEUR et écran à 120 Hz (sinon `emission_demarrer` rend 25) ; haut-parleurs du PC allumés
(consignes dites) ; téléphone branché en USB, application VORQALUX Lab Capture ouverte, sans jeu ancien
(`. $S/env_G.sh && bash "$R" --status`) ; HDR coupé (sinon « appuyez sur Win + Alt + B »).

## 2. Phrases exactes à dire à l'utilisateur

Écrites dans la conversation tant que l'écran est libre ; DITES par le PC (`dire`, et les phrases de
`cadrer`, `cap`, `fin`) pendant une émission.

- Au début (écran libre) : « De combien de minutes disposez-vous ? » Moins de 60 : règle d'omission (§ 4).
  Puis : « Pendant chaque émission, l'écran sera entièrement couvert et le clavier pris : vous ne verrez
  plus cette conversation et ne pourrez pas y écrire. Je vous parlerai par les haut-parleurs du PC.
  N'appuyez sur aucune touche ; Échap arrête l'émission en cas de besoin. Les haut-parleurs sont-ils
  allumés et audibles ? » Si la voix est impossible et qu'aucun second écran n'affiche la
  conversation : ne pas lancer la séance (le cadrage exige de suivre une consigne) et le dire.
- Avant chaque émission (G-C, G-A, secondes émissions), écran libre : « Je vais lancer l'émission <G-C>
  EN PLEIN ÉCRAN sur l'écran principal. Avertissement : la diffusion fait scintiller des motifs à
  5–20 Hz ; déconseillé aux personnes photosensibles ; ne fixez pas l'écran. Elle reste affichée
  pendant toutes les prises de ce programme : n'appuyez pas sur Échap. Répondez « go » pour lancer. »
  Après `emission_demarrer … go` : AUCUNE question (l'utilisateur ne voit plus la conversation) ;
  `emission_etat` (« VIVANTE … ligne start intacte ») et le premier `cadrer` (le front verrouille le
  signal) disent que l'émission s'affiche.
- Avant chaque prise : `dire "Prise <étape> : téléphone en paysage, à environ <D> centimètres de
  l'écran, l'écran entier dans l'image, ses quatre coins visibles. Je cadre d'abord, tenez la
  position."` (32 de près, 64 à double distance). `cadrer` dit sa consigne ; recommencer `cadrer`
  jusqu'à « CONSIGNE : bon » (4 essais au plus, puis filmer quand même et le consigner : la prédiction
  s'applique à l'échelle mesurée, R-4).
- `cap` dit « Ne bougez plus … jusqu'au mot fini », filme (compte à rebours de 3 s, puis s s), puis
  « Fini ».
- `fin` dit « Posez le téléphone, toujours branché » au début et « Rapatriement fini » à la fin.
- Prise témoin (groupe 6, émission continue ARRÊTÉE, écran libre) : la phrase de l'émission (« …
  émission FF1 code 3 EN PLEIN ÉCRAN … ») AVANT CHAQUE prise : `--ff1` lance et arrête l'émetteur
  lui-même.

## 3. Séquence exacte (préfixe `. $S/env_G.sh && ` omis ; un appel par ligne)

| Commande | Durée attendue | Code normal | Sinon |
|---|---|---|---|
| `emission_demarrer GC` | 5 s | 3 (rien lancé) | dire la phrase, attendre « go » |
| `emission_demarrer GC go` | 5 à 60 s (préparation) | 0 | 25 : HDR, écran pas à 120 Hz ou cadence d'états ≠ 20/s (secteur, 120 Hz, Win + Alt + B) ; 29 : une émission vit déjà ou un autre lancement est en cours ; 2 : fichier (≠ registre) |
| `emission_etat` | 2 s | 0 « VIVANTE … ligne start intacte » | 1 : morte, ou journal réécrit / clos (INUTILISABLE) : § 5 |
| `cadrer <étape>` | 20 à 35 s (CALCUL, voix comprise) | 0 « bon » | 28 : consigne ; 1 : non mesuré (écran hors champ) ; 20 : téléphone pas prêt, relancer ; 29 : émission ; 30 : attendre `fin` |
| `cap <étape>` | s + 25 à 35 s | 0 | 23, 27, 29, 30, 20, 1 : § 5 |
| `fin` (EN ARRIÈRE-PLAN, puis ATTENDRE) | volume / (9,0 à 20,6 Mio/s) | 0 ; lire « À REFAIRE » | 1 : relancer `fin` (reprise sûre) ; 30 : un autre `fin` tourne, attendre |
| `reste <étapes du groupe>` | 2 s | 0 « toutes filmées » | « NON FILMÉES », « À REPRENDRE EN -bis », « À VÉRIFIER » : § 5 |
| `emission_arreter` | 1 à 20 s | 0 « arrêt propre » (ou émission déjà arrêtée seule, fin constatée) | 1 : arrêt forcé, journal sans ligne end ou réécrit (l'écrire) ; 2 : aucune émission |

Priorité 1 (jamais coupée ; GC-E4 ouvre : porte d'interprétation de E4 à E6) :

```text
emission_demarrer GC            → phrase, « go »
emission_demarrer GC go ; emission_etat
dire "…" ; cadrer GC-E4 ; cap GC-E4     # 1280×720, de près, 58 s
dire "…" ; cadrer GC-E1 ; cap GC-E1     # 3840×2160, de près, 19 s (D4)
fin                             # groupe 1 : 5,91 Gio, 4,9 à 11,2 min ; ATTENDRE sa dernière ligne
reste GC-E4 GC-E1
dire "…" ; cadrer GC-E3 ; cap GC-E3     # 1920×1080, de près, 58 s
```

Priorité 2 (omise sous 60 min) puis 3, dans la même émission G-C :

```text
cadrer GC-E5p ; cap GC-E5p      # 640×360, de près, 58 s (P2)
cadrer GC-E5 ; cap GC-E5        # 1280×720, DOUBLE distance (64 cm), 58 s (P2)
fin ; reste GC-E3 GC-E5p GC-E5  # groupe 2 : 5,23 Gio, 4,3 à 9,9 min (GC-E3 seule : 2,8 à 6,4 min)
cadrer GC-E2 ; cap GC-E2        # 2560×1440, de près, 20 s (P2)
cadrer GC-E5 ; cap GC-E6        # 640×360, double distance, 20 s (P3, point négatif ; cadrage en 720p)
fin ; reste GC-E2 GC-E6         # groupe 3 : 2,20 Gio, 1,8 à 4,2 min
emission_arreter
```

GC-E6 (priorité 3) n'est filmée dans le groupe 3 que si l'utilisateur a annoncé au moins 108 min
(budget « tout », § 4) ; sinon elle est OMISE : R-7 impose « G-A avant toute priorité 3 », et G-A ne
commence qu'après l'arrêt de l'émission G-C.

Émission G-A (priorité 1 ; GA-E4 en priorité 3) :

```text
emission_demarrer GA            → phrase, « go »
emission_demarrer GA go ; emission_etat
cadrer GA-E1 ; cap GA-E1        # 3840×2160, de près, 13 s
cadrer GA-E3 ; cap GA-E3        # 1920×1080, de près, 54 s
cadrer GA-E4 ; cap GA-E4        # 1280×720, de près, 20 s (P3, point négatif)
fin ; reste GA-E1 GA-E3 GA-E4   # groupe 4 : 6,68 Gio, 5,5 à 12,7 min
emission_arreter
```

Priorité 3, si le temps et la place le permettent, dans cet ordre (R-3 coupe d'abord 7 et 8, puis 6,
puis 5) : groupe 5 (`emission_demarrer GA go`, `GA-E1b`, `GA-E3b`, `fin`, `emission_arreter`) ; groupe 6
(émission ARRÊTÉE ; « go » avant chacune : `bash "$R" --step GT-r3 --ff1 "$F_GA" --distance-cm
"$DIST_PRES_CM" --defer-pull --countdown 3`, idem `GT-t0`, puis `fin`) ; groupe 7 (`emission_demarrer GC
go`, `GC-E1b`, `GC-E3b`, `fin`) ; groupe 8 (`GC-E4b`, même émission que 7, `fin`, `emission_arreter`).
Durées de `fin` : groupe 5 5,1 à 11,7 min ; 6 3,5 à 7,9 ; 7 (7,78 Gio) 6,4 à 14,8 ; 8 1,2 à 2,8.
Avant chaque groupe : place libre (dernière ligne de `fin`) ≥ volume du groupe + 2 Gio, sinon arrêter.

`emission.criterion_e` (ligne `start` du journal, bilan de l'émetteur) : G-A et G-C tiennent en UNE
fenêtre ; en une fenêtre, cette prédiction ne juge rien et aucun avertissement n'est possible. Pour
G-C, « tous » y vaut 1,06 ou 1,22 selon le compteur initial tiré (granularité d'un fichier de deux
chunks, 12,3 états idéaux) : ce n'est PAS une violation du critère (e) (ADR 0012, précisions du lot A5).

## 4. Règle d'omission et budget

Moins de 60 min annoncées : priorité 1 seulement (GC-E4, GC-E1, `fin`, GC-E3, `fin`, `emission_arreter`,
puis GA-E1, GA-E3, `fin`, `emission_arreter`) ; durée prédite 34,9 à 41,3 min (modèle de C0, GC-E1 à
19 s, R-9). Priorité ≤ 2 : 51,9 à 59,7 min ; tout : 107,4 à 123,4 min (GC-E6 seulement dans ce cas, § 3).
Avant la décision D4 (GC-E1 à 17 s) : 34,5 à 40,7 ; 51,5 à 59,1 ; 106,5 à 122,2 min. Si la séance s'arrête
avant GA-E3, G n'est jugeable que sur G-C (l'écrire). `etat_seance` et `groupe <n>` disent à tout
moment ce qui est filmé.

## 5. Échecs

- `cap` 29 (émission absente, morte ou différente) : `emission_etat`.
  - Code 1 (MORTE, ou INUTILISABLE : journal réécrit ou clos) : `fin`, puis `emission_arreter`, puis
    NOUVELLE émission déclarée (`emission_demarrer GC`, phrase, « go », `emission_demarrer GC go`) ; y
    refaire `cap X --suffix bis` ET l'autre mode du critère (E1 ou E3 : `cadrer GC-E3 ; cap GC-E3
    --suffix bis`) ; pour G-C, cette émission n'entre pas dans la plage de la première.
  - Code 0 (VIVANTE, ligne start intacte) : lire la raison de `cap`. « DIFFÉRENTE du plan » (émission
    d'un autre programme ou d'un autre fichier) : `emission_arreter`, puis `emission_demarrer` du BON
    programme (phrase, « go ») ; jamais la même `cap` en boucle.
  - Ne JAMAIS relancer l'émetteur hors de `emission_demarrer`. Une émission s'arrête seule après
    100 min (`--duration 6000`, annoncé par `emission_etat`) : même traitement qu'une émission morte.
- `cap` 23 (émetteur en défaut pendant la prise) : `fin`, puis `emission_etat` et la règle ci-dessus ;
  la prise est en ÉCHEC (reprise « -bis »).
- `cap` 20 ou 1 : lire la DERNIÈRE ligne.
  - « capture À VÉRIFIER » (CAPTURE envoyée, fin de rafale non constatée) : NE PAS relancer la même
    `cap` ; faire la demande affichée (câble, déverrouillage) ; `fin` (lit le téléphone, rapatrie le
    jeu s'il est complet, juge A POSTERIORI la continuité de l'émission) ; `reste X` ; si « À
    REPRENDRE EN -bis » : `cadrer X ; cap X --suffix bis`.
  - « téléphone pas prêt, rien n'est filmé » (20) : faire la demande, puis la même `cap`.
  - « le dossier X existe déjà » (1) : `reste X` dit si la prise est filmée ; sinon `cap X --suffix bis`.
- `cap` 27 (garde-fou des 8 Gio non rapatriés) : `fin` (ATTENDRE), puis la même `cap`.
- Code 30 (`cadrer`, `cap`, `fin`) : une autre commande pilote le téléphone (un `fin` en arrière-plan) :
  attendre sa dernière ligne, puis la même commande. Rien n'a été filmé.
- Prises à refaire : la dernière ligne de `fin` liste « À REFAIRE » (contrôle en ÉCHEC, ou étape close
  SANS JEU : CAPTURE jamais exécutée, jeu absent du téléphone) ; `a_refaire` aussi. Une seule reprise
  « -bis » chacune ; un second échec est publié (K14).
- Cadrage hors fenêtre : § 2 (consigne dite, 4 essais). Code 1 : `dire "L'écran entier doit être dans
  l'image, ses quatre coins visibles."`.
- `emission_demarrer` 25 : HDR (Win + Alt + B), écran pas à 120 Hz ou cadence d'états de l'émetteur
  ≠ 20/s (PC sur secteur, 120 Hz, rafraîchissement dynamique coupé) ; l'émission est alors arrêtée
  aussitôt, rien n'est filmé. Code 2 « ≠ registre » : le fichier de la séance a changé : ARRÊTER,
  refaire la préparation (§ 1).
- Disque plein (`fin` : « libre … Gio ») : arrêter les prises de priorité 3 ; ne rien effacer sans accord.
- `fin` code 1 : la relancer (en arrière-plan, puis ATTENDRE) jusqu'au code 0 ; jamais `--discard` sans
  décision écrite. Si la ligne dit « 26 jeu partiel » pour une étape X, relancer ne change rien :
  garder les images (`bash "$R" --finish "$VQLAB_SESSION/X" --accept-partial` : jeu rapatrié, contrôle
  en ÉCHEC), puis `a_refaire` et la reprise « -bis ».

## 6. Après la séance

```sh
. $S/env_G.sh && emission_arreter          # si une émission vit encore (code 2 : aucune)
. $S/env_G.sh && etat_seance && rm -f D:/dev/VORQALUX/work/wf/PAUSE_SEANCE
. $S/env_G.sh && python -I -B -X utf8 $S/gel-*/g_seance/analyse_G.py --seance $S                 # émissions, prises
. $S/env_G.sh && python -I -B -X utf8 $S/gel-*/g_seance/analyse_G.py --seance $S --emission <ID>
bash $S/analyse/<ID>/decoder.sh            # EN ARRIÈRE-PLAN (≈ 10 min par prise 4K, plus deux ff1-run) ; relancer s'il est arrêté
python -I -X utf8 $S/gel-*/bilan/ff1h_croise_bilan.py --work $S/analyse/<ID>                     # copie FIGÉE
```

Le bilan rend 2 (« entrée illisible ») si `ff1run_eq/types_rejeu.csv` n'a pas la colonne de GMI
attendue (`gmi_cellules_codees_bits`) ou si ses lignes ne portent pas `egaliseur` = `oui` (`ff1-run`
lancé sans `--neighbor-eq`), ou si `ff1run/types_rejeu.csv` porte `egaliseur` = `oui` : relancer la
ligne de `decoder.sh` avec le binaire figé ; si seul un NOM de colonne a changé dans l'outil,
l'ajuster au POINT UNIQUE D'AJUSTEMENT de `tools/ff1h_croise_bilan.py` (AVANT le gel : il est dans
l'empreinte du registre ; après le gel, c'est une modification datée, publiée).

La GMI avec égaliseur ne juge la clause (a) que si `ff1run_eq/verdict.json` atteste que le rejeu EST la
chaîne du verdict : `egaliseur` = `oui`, `exit_code` 0 ou 6, `agreement.states_disagree` = 0,
`fast_decode.neighbor_eq` vrai et `identical` = `compared` > 0 sur `<prise>/dec_eq/rapport` (le
`ff1-run` de `decoder.sh` passe `--fast-decode <prise>/dec_eq/rapport`). Sinon, le bilan écrit « clause
(a) non jugeable pour toute la prise : GMI avec égaliseur NON RECEVABLE (…motif…) » : tous les types de
la prise sont « non jugeable (a) », comptent 0, et le motif est publié tel quel (au code 4, `ff1-run`
écrit `types_rejeu.csv` quand même : c'est pour cela que le verdict est lu). Ne jamais « réparer » une
prise non recevable en relançant avec d'autres options : publier, et expliquer l'écart
(`produit_rejeu.csv`). Les pertes par type (clauses (b) et (c)) viennent de `dec_eq/rapport/types.csv`
du verdict ; `types_rejeu.csv` ne sert qu'à la GMI (ses colonnes `blocs_affiches` et
`produit_pertes_pct` ne comptent que les états évalués).

`analyse_G.py` ne passe au bilan que la PREMIÈRE PRISE VALIDE (contrôle non ÉCHEC, ordre de capture) de
chaque récepteur, avec son RANG dans l'échelle du registre (E1 1, E2 2, E3 3, E4 4, E5' 5, E5 5, E6 6 :
décision D3, E5' et E5 de même rang) ; les autres prises (« -bis » suivantes, prises en ÉCHEC) sont
décodées et publiées à part (`recepteurs.json → autres_prises`). Un récepteur FILMÉ dont AUCUNE prise
n'est valide (`recepteurs.json → filmes_sans_prise_valide`) entre au bilan comme filmé ne comptant pas
(statut ÉCHEC, dans toutes les variantes et les deux lectures), nommé dans chaque ligne de P : il
coupe la contiguïté des rangs plus faibles (D-k7 (ii)) ; il n'est jamais traité comme non filmé. Sans
E1 (rang 1) présent avec une prise valide, P est « non calculable ». `recepteurs.json` porte aussi les
récepteurs prédits lecteurs par le registre (`predits_lecteurs`, E5 compris) et les décisions
appliquées (`regles`). `decoder.sh` porte, pour chaque prise, les commandes de
`FF1_A5_types_meles.md` § 1 : `fast-decode --expect-sha256 <SHA> --neighbor-eq` (verdict), sans
`--neighbor-eq` (publié), `--types exclude-densest` sur la prise 1920 × 1080 (condition 5), et DEUX
`ff1-labreplay ff1-run` : `--out …/ff1run_eq --neighbor-eq --codes affiche --fast-decode
…/dec_eq/rapport` (GMI par type AVEC égaliseur, cellules codées : clause (a), D1 ; comparé au rapport
du verdict, décodé avant) et `--out …/ff1run --codes affiche` (GMI du produit, sans égaliseur :
publiée). Le bilan, écrit pour l'essai croisé, dit « SIMULATION » : lire MESURE (captures à la main,
décodage hors ligne) pour les décodages et les admissions, CALCUL pour P et S.

**Lire le bilan.** Par type : « admis SIM » = D-k2 SANS la clause (a) (b et c seulement, en
information) ; **« admis D-k2 » = règle complète, celle du verdict** : (a) R / GMI AVEC égaliseur ≤ 0,80
(ligne « GMI par type AVEC égaliseur »), (b) pertes ≤ 10 %, (c) Clopper-Pearson ≤ 2 % sur au moins 300
blocs des colonnes « 4 marqueurs » du produit (D2). « non jugeable (a) » : GMI avec égaliseur absente
ou non recevable (ci-dessus), le type compte 0 (jamais admis par défaut) ; « non jugeable » : moins de
300 blocs. La GMI jugée est celle des cellules CODÉES (`gmi_cellules_codees_bits`). La GMI sans
égaliseur est écrite à côté, jamais jugée. **D(r), η, P du verdict : variante « types admis D-k2,
clause (a) avec égaliseur ».** Chaque plage est écrite DEUX fois : **lecture retenue** (un récepteur du
rang compte s'il remplit lui-même D-k7 : E5 peut compter quand E5' ne compte pas) et **lecture
stricte** (le rang 5 ne compte que si E5' ET E5, filmés, comptent) ; les deux sont publiées dans le
rapport, avec la phrase de la décision D3 (fin du bilan, `bilan.json → lectures_P`) ; à rang égal
(E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente : elle ne gonfle jamais P),
l'autre récepteur étant publié à côté (précision d'application de D3 retenue le 2026-12-06, avant le
gel et avant toute capture, par délégation du propriétaire) ; r_min n'est jamais E1. « Plage large démontrée » ne dépend que de E1, E3, E4 (et E2 s'il est filmé) : un refus d'E5' n'y change rien (D5) ; il est publié comme
prédiction DÉMENTIE (la SIMULATION au flou 0,4 le laissait attendre : `registre_G.json → programmes →
G-C → predictions_0_95 → recepteurs → E5' → note_D5`). Planchers (10,67 Kio/s, η ≥ 0,25, F ≥ 2
chunks), point 4 de G-C sur D des types admis par D-k2 : sorties du bilan ; « INCOMPLET » nomme les
récepteurs prédits non filmés.
NET*(E1) et S : `ff1-run --codes tous` sur GC-E1 et GA-E1 (NOT RUN sur capture mêlée). Géométrie
(échelle médiane, étendue, vitesse) : `$S/gel-*/geometrie/`. Prédictions : fonction figée
(`apres_c0_registre.py`) à l'échelle médiane MESURÉE, « tenue / dépassée / démentie », croisées à part ;
débit de fichier de G-A dans la fourchette [NET D5 ; brut efficace] (`registre_G.json →
critere_G_complements`).

**Le VERDICT du bilan n'est PAS le critère de G.** « VERDICT (SIMULATION) : FAIL » liste ses motifs ;
un motif « E5p (flou 0) prédit lecteur, statut … » ou « E5 … » dit seulement qu'un récepteur prédit
lecteur par le registre n'a pas reconstruit le fichier : c'est une prédiction DÉMENTIE (D5), publiée
comme telle, sans effet sur « G démontré » ni sur « plage large démontrée » (E1, E3, E4, et E2 s'il est
filmé). Le critère de G se juge point par point (ADR 0013 Rév. e ; ligne « critère de G » du bilan).

Rapport `docs/reports/G_seance.md` : par émission, critère de G point par point (ADR 0013 Rév. e),
« G démontré hors ligne », « répliqué » ou non, « plage large démontrée » ou la condition qui manque,
phrase de conclusion imposée (`registre_G.json → critere_G_complements → conclusion_imposee`) ; toutes
les prises publiées, échecs compris (K14) ; étiquette MESURE pour les décodages, CALCUL pour P et S.
Dans cette conclusion, la clause de plage s'écrit TOUJOURS avec les deux lectures (règle datée D3,
`critere_G_complements → conclusion_clause_P_D3`), même quand elles sont égales : « plage dynamique
P = X (lecture retenue, r_min = …, D(r_min) = … Kio/s) ; P = Y (lecture stricte, r_min = …, D(r_min) =
… Kio/s) (NET D5, CALCUL sur décodages mesurés) ; » suivie de la phrase de D3 ; une lecture non
calculable s'écrit « non calculable » avec sa raison. Aucun fichier de `$S` portant la série n'y est
copié.

## 7. Corrections après relecture (lot G0, 2026-12-06)

Trois relectures adverses (carrousel, outils, registre). Chaque constat a été vérifié avant d'être
suivi ; aucun n'a été rejeté. Tests de non-régression : `lab/tools/test_seance.py`, classes T17 à T19
(TEST contre les faux), `fast_prod.rs` (Rust). Les choix qui touchent au registre (règle, programme,
type, durée) ne sont PAS faits ici : ils sont posés en DÉCISIONS (§ 1, `registre_G.json → decisions`).
Ces décisions sont TRANCHÉES depuis (2026-12-06) : § 8 ; les lignes 15, 16, 17, 22 et la dernière du
tableau ci-dessous décrivent l'état d'AVANT ces décisions.

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 1. Critère (e) : le pire de trois arrivées n'est qu'un minorant (petits fichiers à `--window` explicite : 1,365 contre 1,119 prédits) | mineur | Vérifié (CALCUL de la relecture, non refait) ; écrit : avertissement de `vorqalux-tx` (« minorant du pire cas »), doc de `CriterionEInfo`, ajout de l'ADR 0012, rapport A5 § 5 point 5 ; test `criterion_e_warns_per_receiver_beyond_the_limit` ; arrivées non densifiées (séance G : une fenêtre) |
| 2. G-C 512 Kio : « 7 états idéaux, tous 1,142 » faux | mineur | Vérifié (TEST, quatre compteurs : tous 1,061 ou 1,224, par type 0,95 à 1,05 ; 12,3 états idéaux) ; corrigé : commentaire de `fast_prod.rs`, ajout de l'ADR 0012, rapport A5 ; § 3 ci-dessus : `criterion_e` en une fenêtre ne juge rien |
| 3. « G-C ≤ 1,15 » généralisé au-delà de 13 fenêtres | mineur | Suivi : « ≤ 1,15 jusqu'à 13 fenêtres ; 1,157 à 40, averti » (ajout de l'ADR 0012) |
| 4. Prise sans jeu passée pour filmée (`reste`, `fin`, `a_refaire`, `groupe`) | bloquant | Vérifié (TEST) et corrigé : `emission.py prises` (filmée seulement si rafale constatée ou jeu rapatrié, variantes « -bis » comprises) ; `reste`, `groupe`, `a_refaire` (étapes closes sans jeu), `fin` (« À REFAIRE », plus de « tout est rapatrié ») ; `cap` : dossier existant refusé avec la consigne `--suffix bis`, « À VÉRIFIER » distingué de « pas prêt » ; § 5 ; test T18 `test_prise_sans_jeu_reprise_bis` |
| 5. Continuité de l'émission jamais jugée pour une prise « à vérifier » | important | Corrigé : `lab-run.sh --finish` (`ff1h_recheck`) juge a posteriori (`emission.py apres --differe` : ligne start intacte et même processus vivant, ou état du journal après la fin de la prise ; horloges relevées si absentes) ; `check_run.py` : `emission_prise.json` absent hors cadrage = ÉCHEC ; test T18 `test_a_verifier_continuite_jugee_a_posteriori` (émetteur vivant : OK ; mort : ÉCHEC, à refaire) |
| 6 et 21. Rapatriement de `fin` concurrent d'un cadrage ou d'une prise ; deux `fin` simultanés | important | Vérifié (aucun verrou) et corrigé : verrou de séance dans `lab-run.sh` (capture, cadrage, `--finish`, `--discard`, réserve ; code 30 ; orphelin repris) ; § 0 et § 5 : attendre la fin de `fin` ; test T18 `test_verrou_de_seance` (verrou vivant, orphelin, deux `lab-run.sh` réels) |
| 7. Écran à 60 Hz : séance à 10 états/s sans alerte | important | Corrigé : `emission.py start` exige 120 Hz ± 0,5 (`refresh_hz_exact`) et une cadence d'états de la ligne `start` à 1 % de 120 / tenue (sinon émission arrêtée, 25) ; `emission_etat` lit la cadence dans la ligne `start` ; `check_run.py` : cadence mesurée à 5 % de la nominale ; doublure `FAKE_VQTX_HZ` ; test T18 `test_ecran_a_60_hz_refuse` |
| 8. Émission plein écran, toujours au premier plan, sur l'unique écran : dialogue impossible pendant une émission | important (HYPOTHÈSE) | Vérifié (un seul écran ; `fast_window.rs` l. 306-308) ; suivi : consignes DITES par le PC (`dire`, synthèse vocale locale, voix française présente), aucune question écrite pendant une émission, question préalable à l'utilisateur (§ 0, § 2) ; texte testé (T18, `VQ_G_VOIX_FICHIER`) ; audibilité et effet sur le premier plan : NOT RUN |
| 9. `cap` 29 sur émission vivante : reprise en boucle | mineur | Corrigé : `emission_etat` rend 1 « INUTILISABLE » pour un journal réécrit ou clos, dit « ligne start intacte » sinon ; § 5 distingue morte / différente du plan ; test T18 `test_integrite_registre_journal_et_arret_seul` |
| 10. SHA-256 du fichier émis jamais comparé au registre | mineur | Corrigé : `emission.py start` (refus 2) et `check` (refus 29) comparent à `fichiers_sha256.txt` de la séance ; même test |
| 11. Double `emission_demarrer go` : trace Python, ou deux émetteurs | mineur | Corrigé : verrou de lancement `.emission-lancement`, pointeur écrit avant `Start-Process` (état « lancement », vu par `emission_etat` et `emission_arreter`), identifiant unique ; test T18 `test_double_lancement` |
| 12. `env_G.sh` cassé par un chemin à espace | mineur | Corrigé : `printf %q` et relecture (`preparer_seance`, `preparer_seance_G.sh`) ; § 1 : chemin sans espace ; test T17 `test_env_g_avec_espace` |
| 13. Deux procédures de préparation contradictoires | mineur | Corrigé : `lab/docs/SEANCE_G.md` § 2.1 renvoie à `preparer_seance_G.sh` ; préparation à la main marquée « essais seulement » |
| 14. `emission_arreter` rend 1 pour une émission arrêtée seule | mineur | Corrigé : 0 si la ligne `end` de son journal (ligne start intacte) est présente ; table du § 3 ; test T18 |
| 15. Ordre E5' / E5 de la contiguïté tranché en sens contraires (fonction contre bilan) | bloquant | Vérifié (TEST) ; outil aligné sur le registre : rang de l'échelle du registre écrit par `analyse_G.py` et suivi par le bilan (E5' avant E5) ; l'option « même rang » est une DÉCISION (`ordre_E5p_E5`) ; test T19 |
| 16. GMI de la clause (a) de D-k2 non fixée (produit ou égaliseur) | bloquant | Vérifié (`ff1run.rs` sans égaliseur) ; DÉCISION `gmi_clause_a` (options chiffrées au registre) ; `--figer` refuse tant qu'elle est ouverte |
| 17. Définition « vus en entier sur 4 marqueurs » non fixée | important | DÉCISION `definition_4_marqueurs` (options au registre) ; même garde |
| 18. Bilan et géométrie hors de l'empreinte et de la copie figée | important | Corrigé : `tools/ff1h_croise_bilan.py` et `docs/reports/data/c0_calage/geometrie` suivis (`SUIVIS`) et copiés dans `$S/gel-<commit>/` ; § 6 lance la copie figée ; test T19 |
| 19. Prise en ÉCHEC reprise en « -bis » : points 2 et 5, P et contiguïté faux ; point 4 de G-C sur les types lus | important | Vérifié (TEST) et corrigé : `analyse_G.py` ne passe que la première prise valide de chaque récepteur (autres publiées à part), bilan : point 4 de G-C sur D admis, récepteurs prédits absents nommés (« INCOMPLET ») ; test T19 ; bilans de l'essai croisé du lot A5 recalculés (mêmes décodages) |
| 20. `Cargo.lock` de `ff1-labreplay` bloque `--figer` | important | Vérifié (`git check-ignore` : non ignoré) ; § 1 : `rm -f crates/fast/labreplay/Cargo.lock` puis `git status` |
| 22. GC-E1 : 6 % de marge sur les 300 blocs de c8:0 | mineur | Vérifié (CALCUL 318,75) ; DÉCISION `duree_GC_E1` (17 s et texte d'avance, ou 19 s et plan révisé) |
| 23. Éléments de la Rév. e absents du registre | mineur | Ajoutés : `critere_G_complements` (fourchette de débit de G-A, lecture « brut efficace » = NET D5 × 1,10 à confirmer ; échecs ; conclusion imposée), `decodage.net_etoile_E1`, `echelle_mediane`, `bilan` |
| 24. GC-E6 (priorité 3) avant G-A | mineur | Suivi (R-7) : GC-E6 seulement avec au moins 107 min annoncées (108 depuis la décision D4, § 8) (§ 3, § 4 ; `lab/docs/SEANCE_G.md`) |
| Question de la republication : aucun type admis en E5' au flou 0,4 (SIMULATION) | - | DÉCISION `type_admis_E5p` (garder ; 60 i/s ; tenue 8 ; c6:0) |

## 8. Décisions du 2026-12-06 (lot G0-bis) : appliquées avant le gel

Décisions prises le 2026-12-06 par délégation du propriétaire, avant le gel du registre et avant toute
capture de FF1-H (D-k3) ; texte, date et raison dans `registre_G.json → decisions` ; plan :
`ARCHITECTURES_plan.md` R-9 ; ADR 0013 Rév. j.

| Décision | Choix | Effet sur la séance et l'analyse (lieu) |
|---|---|---|
| D1 `gmi_clause_a` | `egaliseur` | clause (a) jugée avec la GMI AVEC égaliseur de `ff1-run --neighbor-eq` (`ff1run_eq/`) ; sans elle, « non jugeable (a) », compte 0 ; GMI sans égaliseur publiée (`ff1run/`) (`analyse_G.py`, bilan, registre → `decodage.gmi_par_type`, `admission_D_k2.a`) |
| D2 `definition_4_marqueurs` | `produit` | clause (c) sur les colonnes « 4 marqueurs » de `types.csv` du produit, sans condition sur les cellules observées ; écart à « vus en entier » consigné (registre → `admission_D_k2.c_definition_operationnelle`) |
| D3 `ordre_E5p_E5` | `meme_rang` | contiguïté par rang, E5' et E5 au rang 5 ; P en lecture retenue ET stricte, avec la phrase de D3 (registre → `planchers_D_k7`, `echelle_recepteurs → rang`, `predictions_0_95 → lectures_P` ; bilan) |
| D4 `duree_GC_E1` | `19` | GC-E1 et GC-E1b à 19 s (572 images, 4,42 Gio) ; groupe 1 5,91 Gio, groupe 7 7,78 Gio ; place 17,44 / 21,37 / 41,65 Gio ; présence 34,9 à 41,3 / 51,9 à 59,7 / 107,4 à 123,4 min ; GC-E6 si ≥ 108 min annoncées (`plan_G.tsv`, § 1, § 3, § 4) |
| D5 `type_admis_E5p` | `garder` | signal et capture inchangés ; prédiction d'E5' gardée, SIMULATION contraire écrite à côté (`note_D5`) ; E5' non exigé pour « plage large démontrée » ; un refus est publié comme prédiction démentie |

Tests : `lab/tools/test_seance.py` T17 (plan à 19 s) et T19 (rangs, deux lectures, phrase de D3,
« non jugeable (a) », refus de c2:3 par la clause (a), colonne de GMI absente ou sans la marque
`egaliseur`, commandes de `decoder.sh`, registre). Bilans de l'essai croisé du lot A5 rejoués sur les
mêmes décodages : valeurs inchangées, ajouts seulement (`docs/reports/data/ff1_A5/LISEZMOI.md`).

## 9. Corrections après la relecture adverse du lot G0-bis (2026-12-06)

Deux relectures adverses (outil `ff1-run --neighbor-eq` ; registre et règles). Chaque constat a été
vérifié avant d'être suivi ; aucun n'a été rejeté ; aucune des cinq décisions ni aucun seuil ne
change (précisions d'application : `registre_G.json → decisions → precisions_application`, plan R-9,
ADR 0013 Rév. j). Tests : `lab/tools/test_seance.py` T19 ; `crates/fast/labreplay/tests/ff1_run.rs`.

| Constat | Gravité | Suite donnée (lieu) |
|---|---|---|
| 1 et 7. GMI de la clause (a) acceptée sur la seule marque `egaliseur` = `oui` ; `ff1-run` écrit `types_rejeu.csv` même au code 4 | important | Vérifié (lecture du code : `types_rejeu.csv` écrit avant le retour au code 4) et corrigé : `decoder.sh` passe `--fast-decode <prise>/dec_eq/rapport` (`analyse_G.py`, registre `decodage.gmi_par_type`) ; le bilan lit `ff1run_eq/verdict.json` et exige `egaliseur` = `oui`, code 0 ou 6, 0 état en désaccord, `fast_decode.neighbor_eq` vrai, `identical` = `compared` > 0, rapport `…/dec_eq/rapport` (champ `rapport` ajouté par `ff1-run`, avec l'option seulement) ; sinon toute la prise est « non jugeable (a) », motif publié ; GMI marquée `egaliseur` = `oui` dans `ff1run/` refusée (code 2) ; T19 (code 4, `fast-decode` non identique, rapport sans égaliseur ou autre rapport, `verdict.json` absent) |
| 2. Retrait de la fenêtre de l'égaliseur et remise à zéro par époque non testés | mineur | Vérifié ; test ajouté `neighbor_eq_window_discard_and_epoch_reset_match_the_product` (deux époques, deux états lus sous une mauvaise identité, bandeaux masqués : 2 états retirés, 0 désaccord, `fast-decode` identique) ; mutations (copie hors dépôt, TEST) : sans le retrait, 9 états en désaccord ; sans la remise à zéro, 6 : le test tombe |
| 3. Remise à zéro perdue si le premier état d'une époque sort tôt | mineur | Vérifié (lecture du code) et corrigé : remise à zéro en attente (`reset_pending`) consommée par le premier état rejoué ; identité sans l'option revérifiée (REJEU F-r3, SIMULATIONS) |
| 4. GMI cumulée sur le bourrage, où l'égaliseur est ajusté | mineur | Vérifié et corrigé : avec l'option, colonnes `gmi_cellules_codees_bits` et `cellules_codees_gmi` de `types_rejeu.csv` (cellules codées du code affiché) ; c'est la colonne qui juge la clause (a) (bilan, registre `admission_D_k2.a_colonne`) ; sans l'option, rien ne change |
| 5. `blocs_affiches` et `produit_pertes_pct` de `types_rejeu.csv` sur les seuls états évalués | mineur | Suivi : écrit dans l'en-tête de `ff1run.rs`, le bilan et ce mode d'emploi (§ 6) ; le bilan ne lit dans `types_rejeu.csv` que le type, la GMI, les états évalués et la marque |
| 6. Récepteur filmé dont la seule prise est en ÉCHEC retiré du bilan : P gonflée, lecture stricte annulée ; E1 absent remplacé par le premier présent | important | Vérifié (TEST, scénarios de la relecture) et corrigé : `recepteurs.json → filmes_sans_prise_valide` ; le bilan les compte comme filmés ne comptant pas (toutes variantes, deux lectures), nommés dans les lignes de P ; sans E1 (rang 1) valide, P non calculable ; T19 (E4 refusé, E4, E5' et E1 en ÉCHEC seul, E5' et E1 non filmés) |
| 8. Conclusion imposée à une seule plage : la lecture stricte peut être cachée | important | Corrigé : règle datée `critere_G_complements → conclusion_clause_P_D3` (les deux lectures, même égales, puis la phrase de D3), § 6 ; T19 |
| 9. Le registre ne cite ni R-9 ni la Rév. j ; leur prose hors de l'empreinte | mineur | Corrigé : `textes` les cite ; `textes_empreintes` (SHA-256 de chaque section) recalculé par `--verifier` (TEST : « lecture stricte » changé dans R-9, code 1) ; libellé `lignes_R5` « révisé par R-9 » |
| 10. `ff1-labreplay` gelé sans `--neighbor-eq` non détecté | mineur | Corrigé : `--figer` et `--verifier` sondent `ff1-run --neighbor-eq` (TEST : binaire d'avant « option inconnue », écart ; binaire du lot « … exigés ») ; résultat inscrit (`binaires → ff1-labreplay.exe → ff1_run_neighbor_eq`) ; § 1 étape (c) |
| 11. Règle d'égalité de rang ajoutée sans décision ; le bilan peut prendre E1 comme r_min | mineur | Bilan : r_min jamais E1 (comme le registre). Règle d'égalité (plus grand D(r), prudente) : précision d'application de D3 retenue le 2026-12-06, avant le gel et avant toute capture, par délégation du propriétaire (registre, R-9, Rév. j) |
| 12. Contiguïté écrite deux fois, testée une fois | mineur | Corrigé : T19 compare les deux écritures sur les mêmes cas (comptes et r_min) et passe les scénarios de bout en bout par le bilan |
| 13. Mode d'emploi : `source` une seule fois, liste de `git status` incomplète, `grep -q`, VERDICT FAIL d'un prédit lecteur | mineur | Corrigé : § 1 (préfixe `source tools/env.sh &&` dans chaque appel `cargo`, chemins de `SUIVIS`, première ligne de la sonde affichée (`2>&1`, `head -1`) et quoi y lire) ; § 6 (le VERDICT du bilan n'est pas le critère de G ; E5p ou E5 : prédiction démentie, D5) |
| 14. Rapport A5 § 5 point 3 réécrit en partie | mineur | Corrigé : phrase d'origine rétablie mot pour mot, correction datée ajoutée à la suite |
