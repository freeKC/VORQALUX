# Étude de la pureté des règles latérales : coût et apport d'un seuil plus bas sur les captures réelles

Étude de DIAGNOSTIC du 2026-12-07, POSTÉRIEURE aux mesures, sans effet sur le verdict de
`research/reports/G_seance.md` (règle gelée, registre figé, commit `ec2a81c`) ni sur ceux des séances B et
C0. Elle a été demandée par le propriétaire (`docs/DIRECTIVE_2026-12-07_decisions_seance_G.md`,
ligne de backlog REC-G-18) et ne recommande aucune modification du décodeur de production : la
décision lui appartient. Tout décodage fait ici avec un seuil de pureté autre que 0,95 est un
DIAGNOSTIC, jamais une « réparation » d'une prise.

Version corrigée le 2026-12-07 après relecture adverse (§ 10).

Étiquettes : **MESURE** (pièce déjà publiée), **DIAGNOSTIC** (décodage ou rejeu d'étude sur capture
réelle, images brutes lues sans modification), **CALCUL**, **HYPOTHÈSE**, **NOT RUN**.

Notations : `<travail>` = dossier de travail de l'enquête G sur la machine de calcul ; `<données>` =
bruts des séances (lecture seule). Pièces : `research/reports/data/g_etude_purete_20261207/` (voir son
`LISEZMOI.md`) ; `sorties/` et `scripts/` désignent ses sous-dossiers.

## 1. Résultat en bref

1. **Contrôle (DIAGNOSTIC).** Sans variable d'environnement, le binaire de diagnostic redonne à
   l'octet `codes.csv`, `types.csv` et `progression.csv` de la MESURE sur 7 des 8 prises de la séance G
   (GC-E1 à GC-E5p, GA-E1), et sur F-r3 le `codes.csv` connu avec égaliseur (`749051a8…`). Sur GA-E3,
   un bloc `c2:3` sur 39 884 diffère de la MESURE (binaire Windows) ; le binaire Linux NON rustiné de
   la préparation donne exactement les mêmes sorties que le binaire de diagnostic : l'écart tient à la
   plateforme (système, chaîne de compilation), pas à la rustine (§ 3).
2. **Aucun coût NET mesuré ; un coût LOCAL existe sur GC-E3 et GA-E3 (DIAGNOSTIC, CALCUL).** Sur 16
   prises et 5 seuils (0,95, 0,90, 0,85, 0,80, 0,70) : aucun CRC faux, aucun refus à l'ingestion,
   aucun manifeste refusé ; le fichier a le SHA-256 attendu partout où il est reconstruit, et chaque
   prise le reconstruit à tout seuil plus bas quand elle le reconstruisait à 0,95 ; pour aucune prise
   et aucun type le solde de blocs perdus ne dépasse celui de 0,95 ; les itérations LDPC moyennes
   restent égales ou inférieures. Mais, état par état, des états décodés à 0,95 perdent des blocs aux
   seuils plus bas : GC-E3 `c2:2` 34 blocs dans 13 états à 0,90, 24 dans 11 à 0,85, 10 dans 6 à 0,80,
   8 dans 4 à 0,70 ; GA-E3 `c2:3` 16 dans 7, 15 dans 5, 6 dans 2, 4 dans 1 ; ces pertes sont plus que
   compensées par d'autres états de la même prise ; 0 sur les 14 autres prises (`sorties/etats_en_baisse.csv`).
   Les charges fausses et l'identité des états ne sont comptées que par le rejeu `ff1-run` (3 prises,
   3 seuils, point 4) ; ailleurs, seuls le CRC et le SHA-256 du fichier les contrôlent. Les profils
   denses entièrement décodés à 0,95 (cellules de 2 px : F-r1 à F-r4, F-t3, GA-E1, `c2:2` et `c2:3`
   de GC-E1 et GC-E2) gardent 0 bloc perdu à tous les seuils, ce qui n'éprouve que la marge.
3. **Apport mesuré (DIAGNOSTIC), seulement là où des rangées manquaient :** GC-E5 passe d'INCOMPLETE à
   fichier reconstruit dès 0,90 (`c8:0` : 622 → 72 → 0 bloc perdu sur 1 086 de 0,95 à 0,85) ; GC-E5p
   `c8:0` 40 → 0 ; GA-E3 `c2:3` 87,1 % → 63,5 % de pertes à 0,70, fichier en 18,5 s au lieu de 33,7 s
   (364 → 665 Kio/s) ; GC-E3 `c2:2` 36,1 % → 31,2 %, `c2:3` 12 → 788 blocs décodés ; F-r6 `c2:3`
   3,05 % → 2,73 %. Ailleurs, rien à gagner : les prises décodaient déjà tout, ou leurs types perdus le
   sont par les cellules (GC-E4, GC-E5 et GC-E5p : `c2:2`, `c2:3`, `c4:3` restent à 100 %).
4. **Rejeu `ff1-run --neighbor-eq` à 0,95, 0,80 et 0,70 sur GC-E1, GC-E3, F-r3 (DIAGNOSTIC).** 0
   observation plus proche d'un état voisin, 0 identité douteuse, 0 état incohérent, 0 charge fausse du
   produit, 0 bloc en désaccord du rejeu réel, 0 écart d'étalonnage, à tous les seuils ; l'erreur sur
   les pilotes baisse. La GMI avec égaliseur des types de 2 px monte (GC-E1 `c2:2` 0,92368 → 0,92760
   bit ; F-r3 `c2:3` 0,94413 → 0,94569) ; la GMI sans égaliseur baisse sur GC-E1 `c2:2` (−0,0012 bit
   à 0,70) et F-r3 `c2:3` (−0,0002), pas sur GC-E1 `c2:3` ; celle de `c8:0` baisse de l'ordre de
   10⁻⁵ bit, avec et sans égaliseur ; l'information mutuelle par état de F-r3 baisse à 0,80
   (0,94183 → 0,94161) puis remonte à 0,70 (0,94269).
5. **Où sont les rangées récupérées (DIAGNOSTIC, CALCUL, fenêtre définie au § 4.3).** Trois régimes :
   sur cinq prises (GC-E1, GC-E2, F-r3, GA-E3, GC-E4), 82 à 99 % du gain de rangées propres à 0,80 et
   0,70 se trouve dans les images à cheval sur deux états, et à 0,70 ces images deviennent presque
   entièrement « propres » (F-r3 0,45 → 1,00 ; GC-E1 0,55 → 1,00) ; sur F-r4, F-t3, F-r2 et GC-E3, 45 à
   57 % seulement ; sur GC-E5, 87 à 92 % du gain (seuils 0,90 à 0,70) est HORS des images à cheval :
   c'est la dégradation diffuse de la lecture des règles décrite par l'enquête double distance.
6. **Non compté (NOT RUN) : les rangées démodulées avec un état différent de l'état affiché, rangée
   par rangée** ; les sorties actuelles ne le permettent pas (§ 6). Puisqu'un coût local existe
   (point 2), c'est la mesure qui manque pour en établir la cause.

## 2. Ce qui a été fait, et où

- Binaire de décodage : celui de DIAGNOSTIC de l'enquête double distance (`<travail>/double_distance/
  target-diag/release/vorqalux`, sources `ec2a81c` rustinées par `patch_diag*.py`,
  `research/reports/G_enquete_double_distance.md` § 2), sans aucune modification. Seuil par
  `VQ_DIAG_PURITY` ; étiquette « ref » = AUCUNE variable de diagnostic (les autres sont explicitement
  retirées de l'environnement).
- Binaire de rejeu : `ff1-labreplay` construit à partir de la MÊME copie des sources rustinées, sans
  ligne ajoutée (`scripts/p_build.sh`) : `ff1-run` emploie le front du produit
  (`vq_fast::ff1::Ff1Receiver`, `crates/fast/labreplay/src/ff1run.rs`), qui lit donc `VQ_DIAG_PURITY`
  (`crates/fast/src/ff1/front.rs`, appel de `resolve_row` rustiné). Hors ligne, `--locked`, verrou
  identique à celui de la préparation, rustc 1.100.1, code 0 en 27,7 s ; SHA-256 du binaire
  `73af72a2c842e843…` (`sorties/construction_ff1labreplay.txt`). Le contrôle a été refait avec lui
  (§ 3).
- Décodage : `vorqalux fast-decode --capture <capture> --expect-sha256 <SHA> --neighbor-eq --threads 4`,
  comme le verdict de la séance G (`scripts/p_decode.sh`, `scripts/p_lot.sh`) ; deux décodages à la
  fois, 4 fils chacun. F-r4 (code 5 EXPÉRIMENTAL) n'est lu par ce binaire qu'avec
  `--experimental-codes` : le balayage de F-r4 a été refait avec cette seule option ajoutée
  (`scripts/p_lot_fr4.sh`). Au total, 80 décodages utiles (16 prises × 5 seuils, dont F-r4 avec
  `--experimental-codes`) ; les 5 premiers de F-r4, sans l'option, n'ont rien reçu (NOTHING_RECEIVED,
  aucune image verrouillée).
- Rejeu : `ff1-labreplay ff1-run --neighbor-eq --codes affiche --fast-decode <rapport du même seuil>`
  (`scripts/p_ff1run.sh`, `scripts/p_etape3.sh`).
- Prises et SHA-256 attendus : séance G, `gC_512k.bin` (`f6b642de…`) pour GC-E1 à GC-E5p,
  `gA_12m.bin` (`fb46d22b…`) pour GA-E1 et GA-E3 ; séances B et C0, `ff1.sha256` des `run.json` à côté
  des bruts : `f24m.bin` (`ba396f03…`) pour F-r1, F-r6, F-t3, F-z3, F-z3b, `f30m.bin` (`8c12a893…`)
  pour F-r2, F-r3, F-r4. Pour le rejeu de F-r3, le fichier émis `f30m.bin` présent sur la machine de
  calcul a été contrôlé (SHA-256 égal à celui du `run.json`).
- Résumés : `scripts/p_resume.py` (décodages, dont les états en baisse) et `scripts/p_resume_ff1.py`
  (rejeux), lancés sur la machine de calcul.
- Aucun calcul sur le poste local.

## 3. Contrôle (DIAGNOSTIC) et références publiées

| Pièce | Résultat | Source |
|---|---|---|
| `fast-decode` sans variable, GC-E1, GC-E2, GC-E3, GC-E4, GC-E5, GC-E5p, GA-E1 | `codes.csv`, `types.csv`, `progression.csv` identiques à l'octet à la MESURE de la séance G (21 / 21) | `sorties/controle.txt` |
| idem, F-r3 | `codes.csv` = `749051a8e824f42d…` (valeur connue avec égaliseur), PASS, 36 639 / 36 639 blocs, SHA-256 du fichier attendu | `sorties/controle.txt`, `sorties/prises.csv` |
| idem, GA-E3 | DIFFÉRENT de la MESURE : code 3, 5 127 décodés contre 5 128 (un bloc sur 39 884 ; code 0 identique) | `sorties/controle_GA-E3.txt` |
| binaire Linux NON rustiné de la préparation, GA-E3, mêmes options | `codes.csv`, `types.csv`, `progression.csv` identiques à ceux du binaire de diagnostic (`7304717e…`, `ac0b2713…`, `1a26f82e…`) | `sorties/controle_GA-E3.txt` |
| F-r6, F-t3, F-z3, F-z3b, contre la MESURE publiée avec `--neighbor-eq` (`research/reports/C0_calage.md` § 2) | concordants : F-r6 35 577 / 36 226, itérations 3,009 (publié 3,01), 1 634,75 Kio/s (1 634,8) ; F-t3 36 018 / 36 018, 2,938 (2,94), 860,3 Kio/s ; F-z3 et F-z3b INCOMPLETE, 27 028 / 27 028, 2,826 et 2,460 (2,83 et 2,46) | `sorties/prises.csv`, `sorties/codes.csv` |
| F-r1, F-r2, contre la MESURE publiée SANS égaliseur (`research/reports/FF1_seanceB.md` § 1) | mêmes blocs (30 756 / 30 756 ; 27 494 / 27 494), même temps capteur jusqu'au fichier complet (25,134 s ; 23,567 s) et même débit (977,8 ; 1 303,5 Kio/s) ; itérations non comparables (égaliseur) | idem |
| F-r4 | aucune référence avec égaliseur ; la MESURE sans égaliseur (36 309 / 37 881) n'est pas comparable à 37 881 / 37 881 avec égaliseur | idem |
| `ff1-run` de diagnostic sans variable, GC-E3 | identique à la MESURE sur toutes les sorties hors durées et chemin du rapport (`verdict.json` : seule la clé `fast_decode.rapport` diffère ; code 4, 12 états en désaccord) | `sorties/controle_ff1run_GC-E3.txt` |
| idem, GC-E1 | mêmes écarts que ceux, connus, de la préparation entre Linux et Windows (GMI des types de 2 px à la 9e décimale, une valeur de `states.csv` à 10⁻⁶) ; `types_rejeu.csv` identique | `sorties/controle_ff1run_GC-E1.txt` |
| idem, F-r3 | code 0 ; accord : 621 états, 0 en désaccord, 0 charge fausse, 0 bloc de différence ; valeurs du relevé de référence (`research/reports/data/empreintes_reference/releve.json`) | `sorties/ff1run_verdicts.csv` |

Lecture : la rustine est sans effet en l'absence de variable, sur toutes les prises où une référence
existe. L'écart d'un bloc de GA-E3 tient à la plateforme, pas à la rustine. HYPOTHÈSE : c'est un bloc
décodé à la limite (50e itération), comme le bloc `c2:3` de GA-E3 décrit par l'enquête coset
(`research/reports/G_enquete_coset.md`, § 1) ; non vérifié ici. Ce qui manque vraiment : une empreinte
d'octets de référence de `codes.csv` avec égaliseur pour F-r1, F-r2, F-r4, F-r6, F-t3, F-z3, F-z3b
(les références publiées ci-dessus sont des décomptes, pas des empreintes), et toute référence avec
égaliseur pour F-r1, F-r2 et F-r4 (NOT RUN comme contrôle d'octets).

## 4. Balayage des seuils (DIAGNOSTIC)

### 4.1 Tableau de synthèse

Blocs perdus par type (perdus / affichés quand ils ne sont pas tous décodés) ; « rp » = rangées
propres, moyenne par image. **CRC faux : 0, refus à l'ingestion : 0, manifestes refusés : 0 dans les
80 décodages utiles** (`sorties/prises.csv`, `sorties/codes.csv`, `sorties/types.csv`). Charges fausses :
non comptées par ce décodage (voir § 5).

| Prise (types) | 0,95 (ref) | 0,90 | 0,85 | 0,80 | 0,70 |
|---|---|---|---|---|---|
| GC-E1 (`c2:2`, `c4:3`, `c8:0`, `c2:3`) | PASS, 0 perdu ; rp 0,847 | PASS, 0 ; 0,881 | PASS, 0 ; 0,919 | PASS, 0 ; 0,970 | PASS, 0 ; 1,000 |
| GC-E2 (idem) | PASS, 0 ; 0,733 | PASS, 0 ; 0,762 | PASS, 0 ; 0,793 | PASS, 0 ; 0,828 | PASS, 0 ; 0,951 |
| GC-E3 : `c2:2` / 13 020 ; `c2:3` / 17 169 (`c4:3`, `c8:0` : 0) | PASS ; 4 700 ; 17 157 ; rp 0,935 | PASS ; 4 257 ; 16 857 ; 0,971 | PASS ; 4 133 ; 16 392 ; 0,994 | PASS ; 4 072 ; 16 380 ; 0,999 | PASS ; 4 064 ; 16 381 ; 1,000 |
| GC-E4 : `c2:2`, `c2:3` tous perdus (`c4:3`, `c8:0` : 0) | PASS ; rp 0,907 | PASS ; 0,918 | PASS ; 0,927 | PASS ; 0,941 | PASS ; 0,975 |
| GC-E5 : `c8:0` / 1 086 (`c2:2`, `c2:3`, `c4:3` tous perdus) | INCOMPLETE, 0 / 2 chunks ; 622 ; rp 0,398 | PASS, 44,8 s ; 72 ; 0,673 | PASS, 41,4 s ; 0 ; 0,818 | PASS, 41,4 s ; 0 ; 0,871 | PASS, 41,4 s ; 0 ; 0,898 |
| GC-E5p : `c8:0` / 1 086 (autres tous perdus) | PASS, 43,0 s ; 40 ; rp 0,757 | PASS, 41,4 s ; 0 ; 0,833 | PASS ; 0 ; 0,837 | PASS ; 0 ; 0,841 | PASS ; 0 ; 0,892 |
| GA-E1 (`c2:0`, `c2:3`) | PASS, 0 ; 0,934 | PASS, 0 ; 0,960 | PASS, 0 ; 0,961 | PASS, 0 ; 0,961 | PASS, 0 ; 0,971 |
| GA-E3 : `c2:3` / 39 884 (`c2:0` : 0) | PASS, 33,7 s, 364 Kio/s ; 34 757 (87,1 %) ; rp 0,784 | PASS, 32,8 s, 375 ; 34 393 ; 0,809 | PASS, 29,3 s, 419 ; 33 504 ; 0,837 | PASS, 24,6 s, 499 ; 31 459 (78,9 %) ; 0,869 | PASS, 18,5 s, 665 ; 25 321 (63,5 %) ; 0,968 |
| F-r1 (`c2:1`, 4K) | PASS, 0 ; 0,996 | PASS, 0 ; 0,998 | PASS, 0 ; 0,999 | PASS, 0 ; 0,999 | PASS, 0 ; 1,000 |
| F-r2 (`c2:3`, 4K) | PASS, 0 ; 0,706 | PASS, 0 ; 0,709 | PASS, 0 ; 0,709 | PASS, 0 ; 0,729 | PASS, 0 ; 0,831 |
| F-r3 (`c2:3`, 4K) | PASS, 0 ; 0,815 | PASS, 0 ; 0,858 | PASS, 0 ; 0,898 | PASS, 0 ; 0,961 | PASS, 0 ; 1,000 |
| F-r4 (`c2:5` EXPÉRIMENTAL, 4K, `--experimental-codes`) | PASS, 0 ; 0,798 | PASS, 0 ; 0,850 | PASS, 0 ; 0,901 | PASS, 0 ; 0,970 | PASS, 0 ; 0,997 |
| F-r6 : `c2:3` / 36 698 (4K) | PASS, 15,03 s ; 1 121 ; 0,982 | PASS ; 1 121 ; 0,984 | PASS ; 1 121 ; 0,985 | PASS ; 1 061 ; 0,985 | PASS, 14,93 s ; 1 003 ; 0,985 |
| F-t3 (`c2:0`, 1080p) | PASS, 0 ; 0,926 | PASS, 0 ; 0,966 | PASS, 0 ; 0,992 | PASS, 0 ; 0,994 | PASS, 0 ; 0,996 |
| F-z3 (`c2:0`, 1080p) | INCOMPLETE 0 / 96, 0 perdu ; 0,956 | idem ; 0,987 | idem ; 0,990 | idem ; 0,992 | idem ; 0,995 |
| F-z3b (`c2:0`, 1080p) | INCOMPLETE 0 / 96, 0 perdu ; 0,962 | idem ; 0,987 | idem ; 0,989 | idem ; 0,991 | idem ; 0,993 |

Notes. Durée de reconstruction et débit de fichier : inchangés à tous les seuils pour toutes les prises
complètes à 0,95 et sans perte ; seules changent celles de GC-E5, GC-E5p, GA-E3 et F-r6, données dans
le tableau. F-z3 et F-z3b sont INCOMPLETE à tous les seuils sans perdre un bloc : la prise ne porte pas
assez d'états pour 24 Mio au code 0, erreur de plan déjà établie (MESURE, `research/reports/C0_calage.md`
§ 2). Pour F-r6, `types.csv` compte 36 698 blocs affichés et `codes.csv` 36 226 dans les états
décodés ; le tableau suit `types.csv`. Une seule série par type n'est pas monotone : GC-E3 `c2:3`,
16 380 perdus à 0,80 et 16 381 à 0,70.

### 4.2 Pertes locales, état par état, et marge du code (CALCUL sur `etats.csv`)

Méthode (`scripts/p_resume.py`, `sorties/etats_en_baisse.csv`) : pour chaque prise, chaque seuil s et
chaque type, les états sont appariés par leur clé (époque, compteur) entre le décodage à 0,95 et le
décodage au seuil s ; « blocs perdus localement » = somme de max(0, décodés à 0,95 − décodés à s),
« blocs gagnés » = somme de max(0, décodés à s − décodés à 0,95).

| Prise, type | 0,90 | 0,85 | 0,80 | 0,70 |
|---|---|---|---|---|
| GC-E3 `c2:2` : blocs perdus localement (états) ; gagnés (états) | 34 (13) ; 477 (100) | 24 (11) ; 591 (118) | 10 (6) ; 638 (120) | 8 (4) ; 644 (127) |
| GA-E3 `c2:3` : idem | 16 (7) ; 380 (68) | 15 (5) ; 1 268 (111) | 6 (2) ; 3 304 (158) | 4 (1) ; 9 440 (226) |
| 14 autres prises, tous types | 0 | 0 | 0 | 0 |

Lecture (DIAGNOSTIC, CALCUL). Le solde par type ne baisse jamais, mais des états décodés à 0,95 perdent
des blocs aux seuils plus bas sur GC-E3 et GA-E3, deux prises dont un type dense est au bord du seuil de
son code (31 à 36 % et 64 à 87 % de pertes) ; ces pertes sont plus que compensées par d'autres états et
diminuent quand le seuil baisse. L'écart de plateforme mesuré sur GA-E3 est d'un bloc (§ 3) : les 4 blocs
de GA-E3 à 0,70 sont du même ordre, pas les 34 de GC-E3 à 0,90. Ce calcul ne dit pas si ces pertes
locales viennent de rangées mal attribuées ou de l'aléa d'un décodage à la limite (rangées différentes,
autre trajectoire du décodeur) : il faudrait le décompte par rangée (§ 6, NOT RUN). Les 14 autres prises
n'ont aucun état en baisse ; sur GC-E5, les états présents seulement aux seuils bas (18 états `c8:0`,
16 à 52 pour les autres types) sont des états non observés à 0,95.

Itérations LDPC (`sorties/iterations.txt`) : à tous les seuils plus bas, les itérations moyennes de
chaque code sont égales ou inférieures à celles de 0,95, pour toutes les prises : par exemple F-r3
code 3 : 2,101 (0,95), 2,088, 2,087, 2,075, 2,069 (0,70) ; GC-E1 code 3 : 2,067 → 1,801 ; F-r4
code 5 : 2,361 → 1,884 ; GA-E3 code 3 : 45,59 → 37,98. Deux séries ne décroissent pas d'un seuil au
suivant, tout en restant sous la référence : F-r2 code 3 (1,332 ; 1,231 ; 1,231 ; 1,245 ; 1,288) et
GC-E2 code 2 (2,597 ; 2,518 ; 2,534 ; 2,550 ; 2,544).

### 4.3 Où sont les rangées récupérées : images à cheval

Méthode (CALCUL sur `images.csv` du décodeur, `scripts/p_resume.py`) : phase de chaque image dans
l'état affiché par ajustement linéaire du compteur du bandeau haut (méthode A7 de l'enquête double
distance) ; images « à cheval » = les deux dixièmes de phase contigus où le décodage à 0,95 a le
moins de rangées propres (fenêtre fixée par prise sur la référence) ; part du gain = somme, sur ces
images, du gain de fraction de rangées propres par rapport à 0,95, rapportée au gain total (suppose le
même nombre de rangées par image dans une prise). `sorties/phase.csv`.

Limites de la méthode. Cette fenêtre n'est pas celle de l'enquête double distance (0,4 à 0,6, fixe) :
elle vaut 0,4 à 0,6 pour GC-E4, GC-E5, GC-E5p, GA-E3, F-r4, F-z3, F-z3b, mais 0,6 à 0,8 pour GC-E1,
GC-E2, GA-E1, F-r3, F-r6, F-t3, 0,3 à 0,5 pour GC-E3, 0,5 à 0,7 pour F-r2, 0,7 à 0,9 pour F-r1 (la
phase est mesurée au bandeau haut, avec un décalage propre à chaque prise). Choisie au minimum des
rangées propres de la référence, elle concentre par construction les images qui ont le plus à gagner :
la part du gain qu'on y trouve en est en partie gonflée.

| Prise | Fenêtre | Images à cheval / total | Rangées propres des images à cheval : 0,95 → 0,80 → 0,70 | Hors de ces images : 0,95 → 0,70 | Part du gain dans les images à cheval, 0,80 / 0,70 |
|---|---|---|---|---|---|
| GC-E1 | 0,6-0,8 | 190 / 572 | 0,553 → 0,912 → 0,999 | 0,993 → 1,000 | 96 % / 97 % |
| GC-E2 | 0,6-0,8 | 200 / 602 | 0,201 → 0,482 → 0,853 | 0,997 → 1,000 | 98 % / 99 % |
| F-r3 | 0,6-0,8 | 311 / 932 | 0,452 → 0,886 → 0,999 | 0,997 → 1,000 | 99 % / 99 % |
| GA-E3 | 0,4-0,6 | 358 / 1 622 | 0,155 → 0,484 → 0,871 | 0,962 → 0,996 | 85 % / 86 % |
| GC-E4 | 0,4-0,6 | 168 / 1 742 | 0,136 → 0,420 → 0,758 | 0,990 → 0,998 | 82 % / 89 % |
| F-r4 | 0,4-0,6 | 172 / 932 | 0,399 → 0,934 → 0,995 | 0,888 → 0,997 | 57 % / 55 % |
| F-t3 | 0,6-0,8 | 163 / 932 | 0,794 → 0,994 → 0,995 | 0,954 → 0,996 | 52 % / 50 % |
| F-r2 | 0,5-0,7 | 143 / 932 | 0,111 → 0,180 → 0,495 | 0,814 → 0,892 | 45 % / 47 % |
| GC-E3 | 0,3-0,5 | 314 / 1 742 | 0,828 → 1,000 → 1,000 | 0,959 → 1,000 | 48 % / 48 % |
| GC-E5 | 0,4-0,6 | 344 / 1 742 | 0,164 → 0,382 → 0,486 | 0,456 → 1,000 | 9 % / 13 % |
| GC-E5p | 0,4-0,6 | 326 / 1 742 | 0,118 → 0,154 → 0,426 | 0,904 → 1,000 | 8 % / 43 % |

GA-E1, F-r1, F-r6, F-z3 et F-z3b n'ont pas de creux marqué (rangées propres ≥ 0,86 dans la fenêtre à
0,95) : la fenêtre n'y désigne pas les images à cheval et leur ligne n'est pas interprétée. Pour
GC-E3, le creux est faible (0,83 contre 0,96) : lecture prudente. Sur GC-E5, la part hors des images
à cheval vaut 92, 92, 91 et 87 % de 0,90 à 0,70.

Lecture. Trois régimes (DIAGNOSTIC) : sur GC-E1, GC-E2, F-r3, GA-E3 et GC-E4, le seuil bas admet
surtout des rangées d'images prises pendant un changement d'état, et à 0,70 presque toutes ; sur F-r4,
F-t3, F-r2 et GC-E3, environ la moitié ; sur GC-E5 (et GC-E5p à 0,80), il admet surtout des rangées
d'images ordinaires, dont la règle est mal lue : il y compense un défaut de lecture. HYPOTHÈSE : les
rangées admises dans les images à cheval sont celles contre lesquelles le seuil protège (rangées
mêlées de deux états) ; elles peuvent aussi être dominées par un seul état, la ligne du capteur étant
lue à un seul instant : seul le décompte par rangée (§ 6) le dira.

## 5. Rejeu par `ff1-run` : identité, GMI (DIAGNOSTIC)

Seuils : 0,95 (contrôle), 0,80 et 0,70. 0,70 est le plus bas seuil essayé et il n'a coûté aucun bloc
au solde (§ 4.1) ; aucun seuil plus bas n'a été essayé. `sorties/ff1run_verdicts.csv`,
`sorties/ff1run_types.csv`.

| Prise, seuil | Code | États incohérents ; obs. plus proches d'un voisin ; identité douteuse (sur obs.) | Charges fausses ; blocs en désaccord réel ; écarts d'étalonnage | États en désaccord (coset) | Erreur dure ; sur pilotes | GMI avec égaliseur par type (bit) | GMI sans égaliseur par type (bit) |
|---|---|---|---|---|---|---|---|
| GC-E1, 0,95 | 0 | 0 ; 0 ; 0 (572) | 0 ; 0 ; 0 | 0 | 0,019455 ; 0,018687 | `c2:3` 0,923237 ; `c2:2` 0,923683 ; `c4:3` 0,998812 ; `c8:0` 0,999197 | 0,792224 ; 0,791061 ; 0,998558 ; 0,999065 |
| GC-E1, 0,80 | 0 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 0 | 0,019118 ; 0,018357 | 0,923749 ; 0,926545 ; 0,998827 ; 0,999161 | 0,792358 ; 0,790776 ; 0,998562 ; 0,999047 |
| GC-E1, 0,70 | 0 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 0 | 0,018979 ; 0,018246 | 0,923747 ; 0,927595 ; 0,998848 ; 0,999161 | 0,792278 ; 0,789881 ; 0,998560 ; 0,999047 |
| GC-E3, 0,95 | 4 | 0 ; 0 ; 0 (1 742) | 0 ; 0 ; 0 | 12 (14 blocs) | 0,091158 ; 0,088487 | `c2:3` 0,644611 ; `c2:2` 0,634403 ; `c4:3` 0,998471 ; `c8:0` 0,999126 | 0,409740 ; 0,408778 ; 0,995430 ; 0,999021 |
| GC-E3, 0,80 | 4 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 16 (17 blocs) | 0,089187 ; 0,086654 | 0,653585 ; 0,638811 ; 0,998478 ; 0,999117 | 0,411434 ; 0,409108 ; 0,995458 ; 0,999005 |
| GC-E3, 0,70 | 4 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 10 (11 blocs) | 0,089138 ; 0,086616 | 0,653603 ; 0,639254 ; 0,998480 ; 0,999118 | 0,411433 ; 0,409198 ; 0,995460 ; 0,999006 |
| F-r3, 0,95 | 0 | 0 ; 0 ; 0 (932) | 0 ; 0 ; 0 | 0 | 0,017296 ; 0,016596 | `c2:3` 0,944132 | 0,866226 |
| F-r3, 0,80 | 0 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 0 | 0,017115 ; 0,016376 | 0,944996 | 0,866080 |
| F-r3, 0,70 | 0 | 0 ; 0 ; 0 | 0 ; 0 ; 0 | 0 | 0,016893 ; 0,016223 | 0,945694 | 0,866071 |

Information mutuelle par état (`mi_etat_bits`) : GC-E1 0,930717 → 0,932127 → 0,932535 ; GC-E3
0,692217 → 0,697966 → 0,698140 ; F-r3 0,941833 → 0,941609 (baisse à 0,80) → 0,942688.

Lecture (DIAGNOSTIC, sur ces trois prises et ces trois seuils seulement).

- Aucune observation (image × état) n'est plus proche d'un état voisin, à aucun seuil : l'identité des
  états vus n'est pas dégradée. Le rejeu RÉEL rend exactement les blocs du produit (`reel_corrects` =
  `produit_decodes` pour tous les types, tous les seuils) et aucune charge n'est fausse.
- Le code 4 et les « états en désaccord » de GC-E3 sont ceux du rejeu EN COSET, dont la cause est
  établie par l'enquête coset (règle d'égalité du décodeur au mot nul, blocs décodés à la 50e
  itération) ; leur nombre varie avec les blocs `c2:2` décodés à la limite (12, 16, 10 états) et ne
  dit rien de la pureté.
- La GMI avec égaliseur des types de 2 px progresse (GC-E3 `c2:3` +0,009 bit, `c2:2` +0,005 ; GC-E1
  `c2:2` +0,004 ; F-r3 +0,0016) ; l'erreur dure et l'erreur sur les pilotes baissent ; aucun écart
  d'étalonnage. La GMI SANS égaliseur baisse sur GC-E1 `c2:2` (−0,0012 bit à 0,70) et F-r3 `c2:3`
  (−0,0002), pas sur GC-E1 `c2:3` ni sur les types de 2 px de GC-E3 ; celle de `c8:0` baisse de l'ordre de
  10⁻⁵ bit sur GC-E1 et GC-E3, avec et sans égaliseur. Les rangées admises sont un peu moins nettes ;
  l'égaliseur le rattrape pour les types de 2 px.
- Les cellules qui entrent dans la GMI n'augmentent presque pas (F-r3 : 682 669 750 → 683 990 300,
  +0,19 % ; GC-E1 `c2:2` +0,48 %) alors que les rangées propres passent de 0,815 à 1,000 : sur ces
  prises, les rangées admises sont surtout des observations SUPPLÉMENTAIRES de cellules déjà vues dans
  une autre image, moyennées dans l'état (CALCUL sur ces sorties).
- Étalonnage hors de ces trois prises : NOT RUN.

## 6. Mauvaise attribution d'état : ce qui est compté, ce qui ne l'est pas

Compté (DIAGNOSTIC) : au niveau de l'observation (une image pour un état), l'oracle de `ff1-run`
(`obs_closer_to_neighbour`, `obs_doubtful_identity`, `states_incoherent`) : 0 partout, aux trois
seuils, sur trois prises ; au niveau du bloc, CRC faux : 0 dans les 80 décodages utiles ; charges
fausses : 0 dans les 9 rejeux ; au niveau de l'état, les pertes locales du § 4.2.

Non compté (NOT RUN) : le nombre de RANGÉES démodulées avec un état autre que l'état affiché sur ces
lignes du capteur. Il faudrait : (1) dans le front, un vidage par rangée (image, rangée, état résolu,
pureté par côté, seuil franchi ou non) ; le vidage `VQ_DIAG_ROWS` existant donne les composantes de la
pureté une image sur 25, sans les cellules ; (2) dans `ff1-run`, pour chaque rangée admise, l'erreur
dure de ses cellules contre les cellules régénérées de l'état attribué ET des états voisins c ± 1, et
la part de rangées plus proches d'un voisin ou d'un mélange des deux ; (3) le croisement avec la phase
de l'image (§ 4.3) et avec les états en baisse du § 4.2. Les rangées admises entre 0,70 et 0,95 sont
précisément celles à suivre.

## 7. Conclusion

**Établi sur CES captures (DIAGNOSTIC).** Sur 16 prises de trois séances (8 de G, 4 de B, 4 de C0),
abaisser le seuil de pureté de 0,95 jusqu'à 0,70 n'a produit aucun coût NET mesuré : aucun solde de
blocs perdus au-delà de 0,95, aucun CRC faux, le SHA-256 attendu partout où le fichier est reconstruit,
des itérations LDPC égales ou moindres ; sur les trois prises rejouées par `ff1-run`, aucune charge
fausse, aucune observation d'identité douteuse, aucun écart d'étalonnage. Un coût LOCAL existe : sur
GC-E3 et GA-E3, des états décodés à 0,95 perdent de 4 à 34 blocs selon le seuil (§ 4.2), plus que
compensés par d'autres états ; et la GMI sans égaliseur des types de 2 px baisse de 0,0002 à 0,0012
bit sur GC-E1 et F-r3. L'apport n'existe que là où des rangées manquaient : GC-E5 (fichier reconstruit
au lieu d'INCOMPLETE), GC-E5p (`c8:0` 3,7 % → 0 %), GA-E3 (`c2:3` 87,1 % → 63,5 %, fichier 1,8 fois
plus vite), GC-E3 et F-r6 (quelques points).

**Non établi.** La cause des pertes locales (rangées mal attribuées ou aléa d'un décodage à la limite) :
le décompte par rangée n'est pas fait (§ 6, NOT RUN). Une séance par profil, un seul téléphone, tenu à
la main, une prise par mode et par distance, aucune répétition ; aucun seuil sous 0,70 ; rejeu
`ff1-run` sur trois prises seulement (pas sur GA-E3, où l'apport et les pertes locales sont les plus
grands) ; les profils denses qui décodaient tout à 0,95 n'éprouvent le seuil que par la marge
(itérations, GMI), pas par des pertes ; les seuls types denses au bord du seuil de leur code (GA-E3,
GC-E3, F-r6) y gagnent au solde, et deux d'entre eux montrent les pertes locales.

**Compromis observé.** Au bas d'échelle (GC-E5), le gain est décisif (622 → 0 bloc `c8:0` perdu) et
sans perte locale. Sur les types denses, le seuil bas fait entrer les rangées à risque : sur cinq
prises (GC-E1, GC-E2, F-r3, GA-E3, GC-E4), 82 à 99 % du gain de rangées se trouve dans les images à
cheval sur deux états, sur quatre autres (F-r4, F-t3, F-r2, GC-E3) 45 à 57 % (fenêtre au § 4.3) ; ce
risque a coûté localement 4 à 34 blocs par prise et par seuil sur GC-E3 et GA-E3, pour un gain au
solde de 364 à 9 436 blocs par type sur ces mêmes prises, et aucun mot faux détecté par CRC.

**Pour les deux pistes visées par le propriétaire (proposition de l'étude).** (a) Synchronisation à
décisions souples : sur cinq prises de près, les rangées récupérées sont surtout celles d'images à
cheval (82 à 99 % ; 45 à 57 % sur quatre autres) ; elles portent de l'information exploitable (GMI
avec égaliseur en hausse) mais moins nette (GMI sans égaliseur en baisse sur deux types) et
s'accompagnent de pertes locales sur deux prises : cela plaide pour pondérer chaque rangée selon sa
pureté ou son mélange estimé plutôt que pour un seuil dur (HYPOTHÈSE de conception). (b) Recalage
géométrique local : sur GC-E5, 87 à 92 % des rangées récupérées sont hors des images à cheval ; le
seuil bas y compense une lecture de règle dégradée dans des images ordinaires, que le recalage de la
lecture devrait corriger à la source (enquête double distance, H1) ; un seuil abaissé n'y est qu'un
palliatif (HYPOTHÈSE). (c) Le décompte par rangée du § 6 est le préalable commun aux deux pistes.

## 8. NOT RUN

- Décompte des rangées démodulées avec un mauvais état, et cause des pertes locales du § 4.2 :
  instrumentation absente.
- Seuils sous 0,70.
- `ff1-run` sur les autres prises (dont GA-E3, F-r6, GC-E5) ; étalonnage hors des trois prises
  rejouées.
- Empreinte d'octets de référence avec égaliseur pour F-r1, F-r2, F-r4, F-r6, F-t3, F-z3, F-z3b ;
  toute référence avec égaliseur pour F-r1, F-r2, F-r4 (§ 3).
- Répétabilité, autre téléphone, autre distance : demandent une séance.

## 9. Pièces

Dans `research/reports/data/g_etude_purete_20261207/` :

- `scripts/` : `p_build.sh` (construction de `ff1-labreplay` de diagnostic), `p_decode.sh`,
  `p_lot.sh`, `p_lot_fr4.sh` (balayage), `p_ff1run.sh`, `p_etape3.sh` (rejeux, contrôle non rustiné de
  GA-E3), `p_resume.py`, `p_resume_ff1.py` (résumés). Chemins remplacés par des variables
  (`TRAVAIL`, `DONNEES`, `CHAINE`, `FICHIERS`) ; le lanceur d'accès à la machine de calcul n'est pas
  archivé.
- `sorties/` : `prises.csv` (une ligne par prise et seuil : statut, chunks, SHA-256 du fichier, blocs,
  CRC faux, refus, rangées propres, durée de reconstruction, débit), `types.csv`, `codes.csv`,
  `etats_en_baisse.csv`, `iterations.txt`, `phase.csv`, `controle.txt`, `controle_GA-E3.txt`,
  `controle_ff1run_GC-E1.txt`, `controle_ff1run_GC-E3.txt`, `construction_ff1labreplay.txt`,
  `ff1run_verdicts.csv`, `ff1run_types.csv`, `journal_decodages.txt`, `journal_ff1run.txt` (durées et
  codes de retour).
- Sur la machine de calcul, `<travail>/purete/` (environ 100 Mo) : rapports complets de chaque décodage
  (`runs/<seuil>/<prise>/dec/rapport/`, magasins effacés après relevé du SHA-256 du fichier), sorties
  complètes des rejeux (`ff1run/<seuil>/<prise>/run/`), copie des sources de diagnostic, binaire
  `ff1-labreplay` de diagnostic.

## 10. Corrections après relecture adverse (2026-12-07)

| Constat | Vérification | Correction |
|---|---|---|
| B1 : le solde net masque des pertes locales | Recalculé état par état (`etats.csv`, clé époque + compteur) : GC-E3 `c2:2` 34 / 13, 24 / 11, 10 / 6, 8 / 4 ; GA-E3 `c2:3` 16 / 7, 15 / 5, 6 / 2, 4 / 1 ; 0 ailleurs. Fondé. | `sorties/etats_en_baisse.csv` ajouté ; § 1 (points 2 et 6), § 4.2, § 6, § 7, § 8. |
| I1 : références publiées pour C0 et B | `C0_calage.md` § 2 et `FF1_seanceB.md` § 1 relus ; valeurs concordantes. Fondé. | § 3 (lignes ajoutées, NOT RUN réduit), § 8. |
| I2 : portée de « aucune charge fausse » | Les charges fausses ne sont comptées que par `ff1-run`. Fondé. | § 1, § 4.1, § 6, § 7. |
| I3 : « 82 à 99 % » valable sur cinq prises | `phase.csv` : 45 à 57 % sur F-r4, F-t3, F-r2, GC-E3. Fondé. | § 1, § 4.3, § 7. |
| I4 : fenêtre « à cheval » différente de l'enquête et biaisée | Fenêtres relues dans `phase.csv`. Fondé. | § 4.3 (limites, colonne fenêtre, HYPOTHÈSE). |
| M1 : détail des GMI | `ff1run_types.csv`, `ff1run_verdicts.csv`. Fondé. | § 1 (point 4), § 5. |
| M2 : étalonnage | `etalonnages_diff` 0, erreur sur pilotes en baisse, trois prises. Fondé. | § 1, § 5, § 8. |
| M3 : décompte des décodages | 80 utiles plus 5 sans option sur F-r4. Fondé. | § 2, § 4.1, § 6. |
| M4 : marge seulement | Fondé. | § 1 (point 2). |
| M5 : formulation de l'écart de plateforme | Fondé. | § 1 (point 1), § 3. |
| M6 : plage de GC-E5 ; étiquette de la proposition | 92, 92, 91, 87 % de 0,90 à 0,70 (plage gardée à 87 à 92 %, seuils précisés). Fondé. | § 1, § 4.3, § 7. |
