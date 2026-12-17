# Budget de capacité de l'architecture FF1 (question Q3 du 2026-12-05)

Date : 2026-12-05. Commit de base : `0aeb11c`. Version corrigée après deux relectures adverses
(§ 11). Question : l'architecture actuelle (trame binaire dense de cellules de 2 px, luminance
seule, caméra 3840 × 2160 à 30 i/s, LDPC + RaptorQ) a-t-elle assez de marge physique et
algorithmique pour atteindre plusieurs mégaoctets par seconde sur le couple écran 3200 × 2000 à
120 Hz / Galaxy S24+, ou est-elle intrinsèquement limitée ?

Étiquettes : **MESURE** (physique), **REJEU** (recalcul hors ligne sur une capture réelle),
**TEST**, **SIMULATION**, **CALCUL** (hypothèses énoncées), **NOT RUN**. Rien n'a été filmé pour ce
rapport ; rien n'a tourné sur le téléphone. Aucune durée n'est publiée comme performance.

Pièces : `research/reports/data/capacite/` (CSV, scripts, `commandes.txt` pour tout régénérer).
Outil de labo : `ff1-labreplay ff1-cap` (`crates/fast/labreplay/src/ff1cap.rs`).

Conventions. Kio/s = 1 024 octets par seconde ; Mo/s = 10⁶ octets par seconde (3 Mo/s =
2 930 Kio/s ; 5 Mo/s = 4 883 Kio/s). Rapport signal sur bruit : 20·log10(contraste / σ), en dB
**d'amplitude** (contraste noir-blanc crête à crête) ; le rapport de puissances usuel d'une entrée
binaire, (contraste / 2)² / σ², vaut 6,02 dB de moins. « Information » = cellules × états/s × bits
par cellule (GMI mesurée en REJEU ou capacité calculée). « Utile » = débit de fichier : MESURE pour
F-r3 et F-r4, sinon information × η, avec η = utile mesuré / information mesurée, de 0,749 (F-r3,
code 3) à 0,827 (F-r4, code 5) (CALCUL, `synthese.txt`).

## Résumé

1. **Le binaire à 20 états/s plafonne vers 2 Mo/s, et rien au-delà n'est démontré.**
   Information à 20,000 états/s : 2 332 Kio/s avec le récepteur du produit, 2 541 avec l'égaliseur
   à voisinage (CALCUL sur GMI REJEU de F-r3 ; 2 566 pour l'oracle, non réalisable). L'égaliseur
   apporte × 1,08 à × 1,09 d'information sur trois rafales (REJEU). Utile estimé avec l'égaliseur :
   1 904 à 2 101 Kio/s, à comparer aux 1 990,5 Kio/s déjà MESURÉS sans égaliseur sur F-r4.
   Avec une observation par état, le binaire est borné à 1 bit par cellule et par état : 2 692 Kio/s
   d'information à 20 états/s, 5 219 à 30 états/s et M = 6 (CALCUL). Ce n'est pas une borne
   absolue : au-delà de 30 états/s, le mélange de deux états par pose devient du multiniveau dans le
   temps (point 4).
2. **Une part du résidu fixe est récupérable, mais pas tout.** Après la table exacte des motifs
   3 × 3, il reste 10,2 / 8,3 codes (b = 0 / b = 1). Un décalage par cellule appris sur les états
   pairs et appliqué aux états impairs (validation croisée, REJEU) en retire 30 % et 52 % de la
   variance. Il reste 8,6 / 5,8 codes, contre un bruit d'une image à l'autre de 3,5 codes au plus
   (2,0 à 3,1 sans contamination par l'état précédent). Le reste (environ 8 et 5 codes) n'est
   expliqué ni par la table ni par la cellule : sa récupérabilité n'est pas démontrée.
3. **PAM4 à 2 px : non tranché.** Le modèle mesuré donne × 1,32 sur le binaire avec un égaliseur
   linéaire, × 1,42 en ajoutant la correction par cellule, et × 1,53 à × 1,66 comme borne à voisines
   connues (CALCUL). La seule mesure directe (labo, séance 1, HDR actif, sans égaliseur, 6 à
   12 états) donne × 0,79 (matin) et × 1,16 (midi) (REJEU vqlab). Transposées au modèle, ces mesures
   donnent × 1,01 à × 1,44. Fourchette retenue pour un récepteur réalisable : × 1,0 à × 1,3, absence
   de gain comprise. PAM8 à 2 px reste non tranché : le modèle le sous-estime de 0,25 à 0,50 bit en
   labo.
4. **La cadence a de la marge, mais seulement avec un nouveau traitement du récepteur.** Le mélange
   des états est mesuré sur F-r3 (REJEU) ; la fenêtre efficace E est estimée vers 9 à 11 ms
   (CALCUL). À tenue 5 (24 états/s), le critère actuel du produit (effacement des rangées mélangées)
   donne × 1,15 à × 1,18 en moyenne de phase près de E = 10 ms, mais × 0,88 à la pire phase. Décider sur l'état dominant donne
   × 1,17 à × 1,19 (pire phase × 1,14). À tenue 4 (30 états/s), il faut un décodeur à deux prises
   dans le temps : × 1,40 à × 1,48 en moyenne, × 1,12 à la pire phase. Ces chiffres valent pour les
   deux modèles de bruit (indépendant, ou fixe par état). Au-delà de 30 états/s, le calcul donne
   × 1,44 à × 1,65 avec le récepteur linéaire, et jusqu'à × 1,99 en borne à voisines connues.
   Tout est CALCUL : rien n'a été filmé au-delà de 20 états/s.
5. **Empilement (CALCUL, gains supposés indépendants).**
   - Égaliseur + tenue 4 + M = 12 : 2,44 à 3,71 Mo/s utiles.
   - Avec PAM4 et un égaliseur linéaire : 2,44 à 4,88 Mo/s.
   - 3 Mo/s n'est atteint que dans la moitié haute de la première fourchette, avec trois leviers
     jamais filmés.
   - 5 Mo/s n'est atteint qu'avec la borne à voisines connues (jusqu'à 6,14 Mo/s, détection
     conjointe NOT RUN) ou avec la couleur (NOT RUN).

**Réponse courte à Q3.** L'architecture n'est pas démontrée limitée à 2 Mo/s, et elle n'est pas
démontrée capable de plus. Le binaire à 20 états/s est au bout de sa course (≈ 2 Mo/s, déjà
filmé). Les marges calculées tiennent au récepteur (traitement des mélanges, égalisation
multiniveau, correction par cellule) plus qu'à la physique. Aucune n'a été filmée. Ce qu'il faut
filmer pour trancher est au § 9.

## 1. Données et méthode

| Source | Nature | Usage |
|---|---|---|
| Rafale F-r3 (séance B) : 932 images 3840 × 2160, 621 états, code 3, tenue 6, cadrage 0,964 | MESURE (capture), analysée en REJEU | modèle de canal, mélange temporel |
| `ff1-labreplay ff1-cap`, deux passes | REJEU | régressions par niveau, table des motifs 3 × 3, bruit d'une image à l'autre, contrôle des paires, validation croisée par cellule, poids des états par bande de rangées |
| `research/reports/data/ff1_bord_gauche/F-r3/` | REJEU (lot L8b) | GMI binaires de F-r3 (produit, égaliseur, oracle) |
| `ff1_bord_gauche/quatre_rafales/F-r2, F-r3, F-r4/variantes.csv` (pièces de l'orchestrateur, apparues pendant la correction) | REJEU | GMI produit / égaliseur de F-r2 et F-r4 ; F-r1 absent |
| Séance 1, A-d1 (matin) et A-d1-r2 (midi) : `transfer.csv`, `ramp.csv`, `conditions.csv` du labo | REJEU (labo, vqlab, HDR actif) | niveaux intermédiaires réels PAM4 / PAM8, rampe |
| `modele_canal.py`, `temps.py`, `synthese.py` | CALCUL | capacité par cellule, tenues, leviers |

`ff1-cap` reprend la chaîne de `ff1-edge` : récepteur du produit, homographie recalculée et
contrôlée (932 identiques sur 932), bits affichés régénérés depuis le fichier et le journal.
Chaque observation est rééchantillonnée comme le produit, sur toutes les rangées.

Il y a 311 images partielles. Pour 310 d'entre elles, la mesure temporelle emprunte le champ de
décalages de la dernière observation propre, car le champ d'une observation partielle n'est ajusté
que sur ses rangées propres. L'image 0 n'a pas d'observation propre avant elle : elle est exclue des
moyennes temporelles (`temps.py`, colonne `champ`).

## 2. Modèle de canal mesuré à la cellule de 2 px (F-r3, REJEU)

### 2.1 Réponse et non-linéarité

Régression de la valeur brute v (codes capteur interpolés au centre de la cellule) sur les bits
des voisines, **séparément** pour un bit central à 0 et à 1, sur l'ensemble de l'écran
(407,7 millions d'observations de cellules par niveau, `F-r3/canal.csv`, ligne `tout`) :

| Coefficient (codes) | b = 0 | b = 1 |
|---|---|---|
| Niveau, voisines toutes à 0 | 63,0 | 194,5 |
| Voisine gauche | 22,5 | 7,3 |
| Voisine droite | 26,6 | 9,7 |
| Voisine haute | 24,4 | 9,2 |
| Voisine basse | 25,5 | 8,8 |
| Chaque diagonale | 6,3 | 1,7 |
| Chaque voisine à distance 2 | 0,9 | 0,0 |
| Écart résiduel, modèle linéaire (ensemble des zones mêlées) | 17,9 | 17,1 |
| Écart résiduel, table exacte des motifs 3 × 3 + distance 2 (par zone) | 10,2 | 8,3 |

Niveau isolé : noir 63,0, blanc entouré de blanc 236,3 codes (CALCUL sur ces coefficients).
**Le mélange n'est pas linéaire en codes capteur** : une voisine pèse environ trois fois moins
sur une cellule blanche que sur une noire. C'est la signature attendue d'une courbe de tons
compressive appliquée après un flou linéaire en lumière. Cette interprétation n'est pas vérifiée :
la courbe de tons de FF1 n'est pas mesurée, la trame n'ayant qu'une rampe noir / blanc.

Par zone 8 × 5 (`modele_zones.csv`, moyenne pondérée et extrêmes ; rapports signal sur bruit en
dB d'amplitude) :

| Grandeur | Moyenne | Min | Max |
|---|---|---|---|
| Contraste d'une cellule (voisinage au hasard) | 88,5 | 53,7 | 118,0 |
| Diaphonie gauche / droite (rapportée au contraste) | 0,175 / 0,220 | 0,08 / 0,09 | 0,43 / 0,70 |
| Diaphonie haute / basse | 0,193 / 0,195 | 0,11 / 0,13 | 0,48 / 0,27 |
| Non-linéarité (β₁ − β₀) / contraste, voisines directes | −0,17 à −0,20 | −0,45 | −0,10 |
| Écart résiduel linéaire, b = 0 / b = 1 (codes) | 12,1 / 9,2 | 9,0 / 5,6 | 17,0 / 12,8 |
| Écart résiduel, table des motifs, b = 0 / b = 1 | 10,1 / 8,2 | 7,6 / 4,8 | 15,5 / 11,4 |
| Bruit d'une image à l'autre σ_t, b = 0 / b = 1 | 4,0 / 3,8 | 3,2 / 3,3 | 7,7 / 6,0 |
| Rapport signal sur bruit, résidu linéaire (dB d'amplitude ; puissance : − 6,02 dB) | 18,3 (12,3) | 12,8 | 23,2 |
| Id., table des motifs | 19,6 (13,6) | 14,4 | 24,5 |
| Id., table des motifs + correction par cellule (§ 2.3) | 21,7 (15,7) | 16,4 | 26,2 |
| Id., bruit d'une image à l'autre seul | 27,2 (21,2) | 21,1 | 30,5 |

Carte du contraste (codes, haut de l'écran en première ligne) et du rapport signal sur bruit du
résidu linéaire (dB d'amplitude) :

```
contraste                                   RSB résidu linéaire
 74,8  85,0  84,3  78,1  83,2  89,8  95,6  98,6   15,1 16,8 17,0 18,0 18,5 19,3 19,0 19,1
 73,1  83,8  93,4  95,0  98,2  98,9  91,8 100,0   15,1 17,6 19,4 19,9 20,2 21,9 19,7 20,2
 70,7  74,0 101,4 108,4 106,1  97,0  73,4  94,6   15,0 16,8 20,9 22,4 22,1 17,4 14,6 19,6
 64,0  70,8 101,0 118,0 116,5  92,5  66,4  92,1   14,5 17,3 20,9 23,2 22,9 16,6 13,8 19,0
 53,7  69,1  83,5 101,2 102,0  83,9  84,0  86,7   12,8 15,9 17,2 19,9 19,7 16,7 15,7 17,4
```

Même géographie que le rapport `FF1_bord_gauche.md` (bord gauche et tache zx = 6 les plus
faibles).

### 2.2 Bruit et niveau

Le bruit d'une image à l'autre est mesuré sur les 311 états vus dans deux images : même cellule,
même état, rangées propres et de pureté ≥ 0,995 dans les deux (`F-r3/classes.csv`, ensemble de
l'écran). Les dix classes (bit central, nombre n4 de voisines directes à 1) donnent dix niveaux
moyens réels, intermédiaires grâce au flou :

| Classe (b, n4) | (0,0) | (0,1) | (0,2) | (0,3) | (0,4) | (1,0) | (1,1) | (1,2) | (1,3) | (1,4) |
|---|---|---|---|---|---|---|---|---|---|---|
| Niveau moyen (codes) | 71,9 | 102,3 | 128,7 | 151,1 | 172,5 | 192,0 | 207,0 | 217,0 | 224,3 | 227,5 |
| Écart-type de la classe (codes) | 19,8 | 18,7 | 19,0 | 19,0 | 17,9 | 21,0 | 19,1 | 16,7 | 14,7 | 13,9 |
| σ_t d'une image à l'autre (codes) | 3,0 | 3,0 | 3,6 | 3,9 | 4,0 | 5,3 | 4,2 | 3,3 | 2,6 | 2,7 |

**Contrôle des paires (REJEU, `F-r3/paires_controle.csv`).** La seconde image d'un état est
l'image partielle, et elle porte encore une part de l'état précédent c − 1 (4,5 % en haut de la
zone d'après la régression du § 4.1). Le contrôle mesure la différence d = (image partielle −
image propre) en séparant les cellules :

| Paires (ensemble de l'écran) | b | Paires | d moyen (codes) | σ_t (codes) |
|---|---|---|---|---|
| Toutes | 0 / 1 | 18,9 M / 18,9 M | −3,29 / −3,79 | 3,53 / 3,54 |
| Cellule et 4 voisines directes identiques dans l'état c − 1 | 0 / 1 | 0,63 M / 0,63 M | +0,20 / +0,93 | 3,08 / 2,04 |
| Cellule différente dans l'état c − 1 | 0 / 1 | 9,4 M / 9,4 M | −3,17 / −7,42 | 3,55 / 2,58 |

Lecture :
- L'écart moyen de −3 codes entre les deux images d'un état disparaît quand l'état précédent ne
  change rien autour de la cellule. Il vient donc de la contamination par c − 1 dans l'image
  partielle.
- Cette contamination gonfle aussi σ_t. Le bruit propre d'une image à l'autre vaut 2,0 à 3,1 codes ;
  les σ_t par classe du tableau (3,0 à 5,3) sont des majorants.
- Le modèle garde ces σ_t majorés. La part fixe (résidu − σ_t) y est donc légèrement sous-estimée,
  et le scénario « plancher » du § 3.2 légèrement pessimiste.

La dispersion à l'intérieur d'une classe (14 à 21 codes) est faite de diaphonie au-delà des
voisines directes et d'une part non temporelle. La part non temporelle (résidu moins σ_t, en
variance) représente 83 à 89 % du résidu linéaire et 79 à 85 % du résidu de la table des motifs
(CALCUL sur les moyennes du tableau). « Non temporelle » veut dire stable sur 33 ms, pas connue du
récepteur : le § 2.3 mesure la part effectivement récupérable par une correction par cellule.

Réserves. Les paires n'existent que dans le haut de la zone : la seconde image d'un état est
l'image partielle, propre en haut seulement. Les zones des deux rangées du bas prennent donc la
courbe de l'ensemble. La rangée zy = 2, voisine de la transition, garde un σ_t plus élevé (4,5 à
7,7 codes). Hypothèses du modèle : bruit gaussien, part fixe interpolée linéairement entre noir et
blanc, indépendance entre cellules après égalisation.

### 2.3 Part récupérable par cellule : validation croisée (REJEU)

Méthode (`ff1-cap --table`, seconde passe) :
- résidu r = v − table[zone, motif 3 × 3 + distance 2], la table venant de la première passe ;
- pour chaque cellule et chaque bit central, un décalage moyen est appris sur les états de compteur
  pair, puis retranché des observations des états impairs, et réciproquement ;
- la variance de test est corrigée de l'erreur d'estimation du décalage, facteur (1 + 1/n), avec
  n ≈ 200 observations d'apprentissage par cellule et par bit ;
- les deux images d'un même état tombent toujours du même côté de la partition ;
- la table est apprise sur tous les états, mais chaque motif de chaque zone en compte environ 8 000 :
  le biais qui en résulte est négligeable.

| `F-r3/validation_croisee.csv` | b = 0 | b = 1 |
|---|---|---|
| Écart résiduel après la table des motifs, états de test (codes) | 10,25 | 8,35 |
| Après retrait du décalage appris sur les autres états (codes) | 8,59 | 5,81 |
| Part de la variance retirée (ensemble) | 0,298 | 0,515 |
| Part retirée, par zone | 0,09 à 0,57 | 0,17 à 0,79 |
| Part retirée de la composante non temporelle (CALCUL, σ_t = 3,53) | 34 % | 63 % |
| Écart restant non temporel, avec σ_t majoré / propre (CALCUL) | 7,8 / 8,0 | 4,6 / 5,4 |

Lecture : une correction par cellule et par niveau, apprise sur d'autres états, retire réellement
un tiers à deux tiers de la part non temporelle (REJEU). Il reste environ 8 codes sur les cellules
noires et 5 sur les blanches. Ce reste n'est expliqué ni par le voisinage 3 × 3, ni par une
constante de cellule. Ses causes possibles (voisines plus lointaines, interactions entre motif et
phase d'échantillonnage, défauts du capteur) ne sont pas mesurées, et sa récupérabilité n'est pas
démontrée.

## 3. Capacité par cellule

### 3.1 Binaire : GMI de F-r3 et modèle

| Récepteur (état moyen, F-r3, code 3) | GMI (REJEU) | Modèle (CALCUL) |
|---|---|---|
| Produit actuel (`a-hist64x2-w8`) | 0,866 | 0,871 (sans égaliseur) |
| Étalonnage aveugle 8 × 5 | 0,879 | - |
| Égaliseur à voisinage aveugle + produit | 0,944 | 0,955 (égaliseur linéaire MMSE) |
| Égaliseur + correction par cellule (§ 2.3) | - | 0,969 (hypothèse H-e) |
| Égaliseur et étalonnage oracles (non réalisable) | 0,953 | - |
| Voisines connues, modèle linéaire par niveau | - | 0,997 |

Aucun paramètre du modèle n'est ajusté sur la GMI. L'accord, à 0,005 et 0,011 bit près, est une
**vérification sur la même rafale**, pas une validation indépendante. Sur les autres rafales
(REJEU, pièces de l'orchestrateur), l'égaliseur donne aussi un gain : F-r2 (tenue 8) passe de
0,911 à 0,981 (× 1,077), F-r4 de 0,895 à 0,970 (× 1,084).

### 3.2 Entrée à M niveaux sur le canal mesuré (CALCUL)

Hypothèses :
- H-a : les niveaux reçus d'une cellule isolée sont régulièrement espacés entre noir et blanc (une
  pré-distorsion de la courbe de tons à l'émission est supposée possible) ;
- H-b : le bruit est gaussien, de variance = part fixe interpolée + σ_t² / (nombre d'images) ;
- H-c : noyau de diaphonie moyen des deux régressions ; dans les scénarios « égaliseur linéaire »,
  la non-linéarité mesurée est comptée comme bruit (terme croisé) ;
- H-d : symboles indépendants et équiprobables ;
- H-e : pour les scénarios « + cellule », la baisse de variance du § 2.3 est retirée de la part
  fixe ; pour le scénario linéaire, on suppose qu'elle vaut aussi après le modèle linéaire (non
  mesuré).

22,7 % des cellules d'un état sont vues dans deux images (`F-r3/observations.csv`). Moyenne
pondérée des 40 zones, en bits par cellule et par état (`capacite_m.csv`, `etat_F-r3`) :

| Récepteur | M = 2 | M = 4 | M = 8 | Pire zone, M = 2 / M = 4 |
|---|---|---|---|---|
| Sans égaliseur (diaphonie comptée comme bruit) | 0,871 | 1,016 | 0,984 | 0,53 / 0,48 |
| Égaliseur linéaire MMSE 2D (voisines inconnues) | 0,955 | 1,256 | 1,194 | 0,65 / 0,58 |
| Id., terme de non-linéarité annulé (`lineaire_sans_nl`) | 0,977 | 1,342 | 1,255 | 0,69 / 0,59 |
| Égaliseur linéaire + correction par cellule (H-e) | 0,969 | 1,374 | 1,333 | 0,72 / 0,68 |
| Voisines connues, modèle linéaire par niveau (borne) | 0,997 | 1,522 | 1,451 | 0,94 / 0,90 |
| Voisines connues, table exacte 3 × 3 + distance 2 (borne) | 0,999 | 1,653 | 1,622 | 0,98 / 1,08 |
| Id. + correction par cellule (borne) | 1,000 | 1,820 | 1,904 | 1,00 / 1,30 |
| Bruit d'une image à l'autre seul (plancher, non atteignable) | 1,000 | 1,983 | 2,567 | 1,00 / 1,77 |

La non-linéarité coûte, au récepteur linéaire, 0,086 bit en PAM4 et 0,022 bit en binaire
(scénario `lineaire_sans_nl`, ligne 3 contre ligne 2). Les lignes « voisines connues » sont des
bornes de détection conjointe : une égalisation itérative ou à retour de décisions s'en
approcherait peut-être (NOT RUN). La dernière ligne suppose tout le non temporel retiré, ce que le
§ 2.3 ne montre pas ; ce n'est pas un objectif.

### 3.3 Confrontation aux niveaux intermédiaires réels (séance 1)

Conditions de la séance 1 :
- labo, HDR actif, 6 à 12 états par condition ;
- démodulateur du labo : égalisation locale par pilotes, sans voisinage ;
- niveaux PAM aux codes 0, 85, 170, 255, non pré-distordus.

Colonnes du tableau (`confrontation_lab.csv`) :
- « Gauss (niveaux mesurés) » : information d'un mélange gaussien construit sur les niveaux et
  écarts résiduels mesurés de la condition PAM ;
- « Prédite » : prédiction faite depuis le binaire de même cellule et de même rafale. C'est un
  prédicteur **différent** du modèle du § 3.2 : courbe de tons de la rampe en grandes plages, bruit
  interpolé linéairement, pas de noyau de diaphonie ni d'égaliseur MMSE.

| Rafale | Condition | IM labo (REJEU vqlab) | Gauss (niveaux mesurés) | Prédite depuis le binaire | Binaire, même cellule (REJEU vqlab) |
|---|---|---|---|---|---|
| matin | PAM4 4 px | 1,426 | 1,548 | 1,502 | 0,985 |
| matin | PAM4 4 px (rs) | 1,478 | 1,576 | 1,593 | 0,995 |
| matin | PAM8 4 px | 1,774 | 1,873 | 1,520 | 0,985 |
| matin | **PAM4 2 px** | **0,523** | 0,652 | 0,681 | **0,665** |
| midi | PAM4 4 px | 1,728 | 1,732 | 1,668 | 1,000 |
| midi | PAM4 4 px (rs) | 1,739 | 1,739 | 1,760 | 1,000 |
| midi | PAM8 4 px | 2,308 | 2,338 | 1,810 | 1,000 |
| midi | **PAM4 2 px** | **0,826** | 0,924 | 0,756 | **0,711** |

Ce que la confrontation valide, et ce qu'elle ne valide pas :
- Le gaussien à niveaux mesurés surestime l'information mesurée de 0,00 à 0,13 bit (estimateur du
  labo sur une valeur souple quantifiée ; queues non gaussiennes).
- Le prédicteur simple s'écarte de la mesure de −0,07 à +0,16 bit pour PAM4 (8 lignes, dont 2 à
  2 px, 6 à 12 états chacune). Il **sous-estime** PAM8 de 0,25 à 0,50 bit, l'écart le plus grand
  de la confrontation : les voisines d'une cellule PAM sont en moyenne moins contrastées que
  celles d'une cellule binaire, et le bruit interpolé depuis le binaire contient trop de diaphonie.
  Le même mécanisme vaut pour le modèle FF1, dont la part fixe vient du binaire.
- La confrontation valide, au premier ordre, l'interpolation du bruit par niveau. Elle ne valide
  pas l'égalisation multiniveau (hypothèse H-c), qui produit tout le gain du § 3.2 : aucune donnée
  multiniveau n'a été rejouée avec un égaliseur à voisinage.
- Les niveaux mesurés sont plus bas que les niveaux prédits de 7 à 30 codes, surtout en bas et au
  milieu de l'échelle. Deux raisons : le noir d'une cellule binaire contient la diaphonie de
  voisines blanches une fois sur deux ; la rampe (HDR actif, courbe dépendant du contenu) a été
  prise sur une autre image.

### 3.4 PAM4 à 2 px : ce qui est tranché et ce qui ne l'est pas

`pam4_2px.csv` (rapport d'information PAM4 / binaire à la même cellule) :

| Source | Matin | Midi | Étiquette |
|---|---|---|---|
| Mesure directe, labo (HDR actif, sans égaliseur, 6 à 12 états) | × 0,786 | × 1,162 | REJEU vqlab |
| Modèle de F-r3, égaliseur linéaire | × 1,315 | × 1,315 | CALCUL |
| Écart du labo transposé au modèle, additif (bits) | × 1,150 | × 1,389 | CALCUL indicatif |
| Id., relatif (rapport mesure / prédiction) | × 1,010 | × 1,437 | CALCUL indicatif |
| Id., relatif, prédiction à niveaux réguliers (hypothèse H-a) | × 1,073 | × 1,523 | CALCUL indicatif |

Les transpositions appliquent l'écart observé d'un prédicteur plus simple au modèle MMSE, qui n'a
jamais été confronté à des niveaux PAM réels : ce n'est pas une barre d'erreur du modèle.

Ce qui est tranché :
- sans égaliseur, en labo, PAM4 à 2 px a perdu une fois et gagné une fois (REJEU) ;
- dans le modèle, la non-linéarité ne ferme pas la piste (0,09 bit) ;
- dans le modèle, la diaphonie la ferme au bord : pire zone PAM4 0,58 contre 0,65 en binaire au
  récepteur linéaire.

Ce qui ne l'est pas : le gain avec un égaliseur réel. Fourchette retenue pour un récepteur
réalisable : **× 1,0 à × 1,3**, absence de gain comprise. Les bornes à voisines connues (× 1,53 à
× 1,66) supposent une détection conjointe jamais écrite. PAM8 à 2 px n'a jamais été filmé, et le
modèle le place sous PAM4 (1,19 contre 1,26 bit) alors qu'il sous-estime PAM8 en labo : non
tranché.

## 4. Dimension temporelle

### 4.1 Mesure du mélange sur F-r3 (REJEU)

Pour chaque image et chaque bande de 10 rangées de cellules, v est régressé sur les bits des
états c − 1 à c + 2 (`temps_images.csv` ; sortie complète `temps_bandes.csv`, hors dépôt) :

| Mesure | Valeur |
|---|---|
| Images pures (toutes bandes ≥ 95 % d'un état) | 621 sur 932 ; poids de l'état dominant 0,9985 à 0,9989 |
| Images partielles | 311 (une sur trois, motif périodique), dont 310 mesurées (image 0 exclue) ; rangées propres du produit 0,451 en moyenne |
| Poids de l'état précédent dans les images partielles, haut / milieu / bas de la zone | 0,045 / 0,089 / 0,228 |
| Pente de ce poids sur la hauteur de la zone | 0,182 (quartiles 0,175 ; 0,190), stable sur la rafale |

Lecture. À 30 i/s et 20 états/s, les trois phases image / état reviennent toutes les trois images.
Une image sur trois voit la fin du changement d'état, avec un mélange qui passe de 4,5 % en haut à
23 % en bas. Écran et capteur balaient dans le même sens, à des vitesses voisines. La phase reste
verrouillée sur toute la rafale (même constat que `FF1_hauts_rendements.md` § 4.1 à 15 états/s).
Aucun état n'est vu seulement en mélange : chaque état a au moins une image pure.

### 4.2 Fenêtre efficace E (CALCUL)

La pente mesurée vaut ρ / E, où ρ est le décalage temporel entre le haut et le bas de la zone et
E la fenêtre efficace (pose de 8 ms élargie par la réponse de l'écran). Hypothèses (`temps.txt`) :
- le capteur est lu dans le sens des rangées de l'écran et dans le même sens que le balayage du
  panneau. Le sens opposé donnerait ρ ≈ 11,4 ms, donc E ≈ 63 ms, incompatible avec une pose de
  8 ms ;
- le défilement du capteur vaut 6,541 ms pour 2 160 rangées (`frames.jsonl` de F-r3). La zone
  couvre 1 600 rangées écran × 0,973 (échelle verticale moyenne, `echelles.csv`), soit 1 557 rangées
  capteur, lues en 4,72 ms ;
- le panneau balaie la zone en 6,67 ms s'il occupe toute la période de 8,33 ms, ou en 6,40 ms avec
  environ 4 % de suppression verticale.

On obtient ρ = 1,68 à 1,95 ms, donc **E ≈ 9,2 à 10,7 ms**. Les calculs suivants couvrent E = 8 à
14 ms et donnent, entre crochets, la valeur à E = 10 ms. La rafale T5 du § 9 vérifiera E.

### 4.3 Couverture des tenues 5 et 4 (CALCUL)

Hypothèses : ρ = 0,182 × E ; phase uniforme ; images à 30,000 i/s (`temps_tenues.csv`). Fraction
des couples (état, rangée) :

| Tenue (états/s) | Vus au moins une fois proprement | Vus seulement en mélange de deux états | Jamais vus |
|---|---|---|---|
| 6 (20) | 1,000 | 0 | 0 |
| 5 (24) | 0,867 à 1,000 [0,977] | 0 à 0,133 [0,023] | 0 |
| 4/5 alternées (26,7) | 0,746 à 0,892 [0,855] | 0,108 à 0,254 [0,145] | 0 |
| 4 (30) | 0,623 à 0,782 [0,732] | 0,218 à 0,377 [0,268] | 0 |
| 3 (40) | 0,372 à 0,534 [0,480] | 0,455 à 0,628 [0,520] | 0 à 0,010 |

La phase est quasi figée pendant une rafale : ces fractions sont des moyennes sur des rafales
différentes. Une rafale donnée est soit presque entièrement propre, soit mélangée sur une large
part de ses états pendant toute sa durée. Le décalage ρ entre le haut et le bas de la zone (1,5 à
2,6 ms) ne couvre qu'une petite partie de la période de phase (33,3 ms à tenue 4) : toute la zone
est à peu près à la même phase.

### 4.4 Information par seconde selon le traitement des mélanges (CALCUL)

Une observation mélangée vaut y = w·x(n) + (1 − w)·x(n + 1) + bruit. Le poids w est connu par la
date de la rangée (pose, défilement, phase estimée sur les règles).

Trois récepteurs :
- **efface** : les rangées de pureté < 95 % sont effacées, comme le produit actuel ;
- **dominant** : une observation mélangée est décidée sur l'état dominant (poids 1), sans
  treillis ;
- **traite** : treillis à deux états par cellule sur les deux prises (poids connus).

Deux modèles de bruit, de même écart-type total σ = 0,221 du contraste (récepteur linéaire du
§ 3.2) :
- **indépendant** : σ tiré à chaque observation ;
- **fixe par état** : σ_t = 0,047 par observation, plus σ_f = 0,216 commun aux observations d'un
  même état. C'est ce que mesure le § 2.2 ; le décodeur l'ignore, et on retient son meilleur
  facteur de confiance (kdec ∈ {1 ; 1,25 ; 1,5}).

Méthode d'estimation :
- information mutuelle généralisée du décodeur, calculée sur les mêmes tirages : borne inférieure
  atteignable, égale à l'information mutuelle quand le décodeur est adapté ;
- 12 phases × 3 000 états, graine 7 (`temps_information.csv`) ;
- estimation par phase ≤ 1 bit dans tous les cas ;
- dispersion d'une graine à l'autre (graines 7 à 11, `temps_dispersion.csv`) : ±0,005 sur les
  rapports moyens, ±0,03 sur les rapports à la pire phase.

Rapports d'information par seconde à la tenue 6 (même σ, même bruit, même E ; tenue 6 au meilleur
récepteur), E = 8 à 14 ms, deux modèles de bruit, [E = 10 ms] :

| Tenue | Efface : moyenne (pire phase) | Dominant : moyenne (pire phase) | Traite : moyenne (pire phase) |
|---|---|---|---|
| 5 (24/s) | × 1,03 à × 1,20 [1,15 à 1,18] (× 0,88) | × 1,17 à × 1,19 (× 1,14) | × 1,19 à × 1,20 (× 1,18) |
| 4/5 (26,7/s) | × 0,98 à × 1,17 (× 0,81) | × 1,18 à × 1,30 (× 1,05) | × 1,29 à × 1,33 (× 1,27) |
| 4 (30/s) | × 0,86 à × 1,12 (× 0) | × 1,17 à × 1,41 (négative : pire que l'effacement) | × 1,40 à × 1,48 [1,42 à 1,48] (× 1,12) |
| 3 (40/s) | × 0,73 à × 1,01 | × 1,12 à × 1,41 | × 1,45 à × 1,60 (× 1,39) |
| 2 (60/s) | × 0,37 à × 0,87 | × 0,96 à × 1,35 | × 1,44 à × 1,65 (× 1,33) |

Lecture :
- Tenue 5 avec le critère actuel : gain moyen de × 1,15 à × 1,18 près de E = 10 ms, mais perte à la
  mauvaise phase (× 0,88 ; × 0,87 à × 0,92 selon les graines).
- Tenue 5 avec la seule décision sur l'état dominant (sans treillis) : × 1,17 à × 1,19, sans perte
  à la pire phase (× 1,14).
- Tenue 4 : le gain exige le treillis. Effacer perd toute la rafale à la mauvaise phase (critère
  des rangées propres). Décider sur l'état dominant donne, à certaines phases, une information
  négative : il vaut alors mieux effacer, ce qu'un récepteur connaissant la phase peut choisir.
- Les deux modèles de bruit donnent des rapports proches pour les récepteurs « traite » (× 1,41 à
  × 1,42 contre × 1,48 à × 1,49 à tenue 4, E = 10 ms).

Coût de calcul du treillis : deux états par cellule et par paire d'images, ≈ 1,1 M cellules ;
ordre de grandeur NOT RUN.

### 4.5 Au-delà de 30 états/s (CALCUL)

Une caméra à 30 i/s fournit 30 échantillons par seconde et par cellule. Au-delà de 30 états/s
binaires, chaque pose mélange deux états, ce qui donne 3 à 4 niveaux reçus : c'est du multiniveau
dans le temps, soumis à la même limite de bruit qu'un PAM. L'information peut alors dépasser 1 bit
par cellule et par image si le rapport signal sur bruit le permet. Rapport à la tenue 6, mélanges
traités :

- récepteur linéaire : × 1,44 à × 1,65 à 40 et 60 états/s, contre × 1,40 à × 1,48 à 30 états/s ;
- borne à voisines connues (σ = 0,132) : × 1,64 à × 1,99, contre × 1,49 à × 1,50 à 30 états/s.

La cadence n'est donc pas fermée au-delà de 30 états/s : elle y devient un levier de même nature
que PAM4, avec les mêmes conditions (rapport signal sur bruit, détection conjointe). Elle perd
beaucoup par état (0,47 à 0,76 bit par état à 40 et 60 états/s au récepteur linéaire), et n'a
jamais été filmée. La pose de 8 ms est une contrainte de plus : l'allonger élargit les mélanges, la
raccourcir augmente le bruit.

## 5. Dimension spatiale

### 5.1 Surface utilisée (CALCUL, `geometrie.csv`, `crates/fast/src/layout.rs`)

La trame réserve 10 M pixels de chaque côté (marqueurs 8 M, règles latérales 8 M, bandeaux et
rampes en haut et en bas) ; pilotes 1 cellule sur 64.

| Module M | Zone de données | Part de l'écran | Cellules de données | Rapport |
|---|---|---|---|---|
| 20 (actuel) | 2800 × 1600 | 70,0 % | 1 102 500 | × 1,000 |
| 16 | 2880 × 1680 | 75,6 % | 1 190 700 | × 1,080 |
| 12 | 2960 × 1760 | 81,4 % | 1 282 050 | × 1,163 |
| 8 | 3040 × 1840 | 87,4 % | 1 376 550 | × 1,249 |
| 6 (minimum du format) | 3080 × 1880 | 90,5 % | 1 425 136 | × 1,293 |
| écran entier, sans marges | 3200 × 2000 | 100 % | 1 600 000 | × 1,451 (borne) |

M est annoncé par le bandeau (M = 12 déjà prévu par `FF1_hauts_rendements.md`). Les cellules
ajoutées sont en bordure, là où le canal est le plus faible (§ 2.1). Gain d'information (CALCUL) :
× 1,111 à × 1,163 à M = 12, × 1,200 à × 1,293 à M = 6. La borne basse crédite les cellules
ajoutées de l'information de la pire zone (0,65 contre 0,955 bit au récepteur linéaire).
Verrouillage, lecture des bandeaux et des règles à M ≤ 12 : NOT RUN. Si le verrouillage échoue, le
gain est nul.

### 5.2 Échantillonnage

Échelle mesurée sur F-r3 : 0,927 à 1,024 pixel capteur par pixel écran selon l'axe et la position
(`ff1_bord_gauche/F-r3/echelles.csv`, REJEU), soit 1,85 à 2,05 pixels capteur par cellule et par
axe, et 3,5 à 4,1 par cellule. L'écran entier occupe ≈ 81 % de la largeur et 90 % de la hauteur du
capteur 3840 × 2160. En rapprochant le téléphone, la hauteur limite l'échelle à 2160 / 2000 = 1,08
(+11 %, sans marge de cadrage ; CALCUL). Plus d'échelle n'ajoute pas de cellules : elle améliore
l'échantillonnage de chacune.

### 5.3 Structures de 1 px (rappel, séance 1, REJEU vqlab)

`bin-c1` : 30 % d'erreurs symbole, 0,154 (matin) et 0,162 bit (midi) par cellule, contre 0,665
et 0,711 pour `bin-c2` (`lab_conditions.csv`). Rapporté à la surface (4 cellules de 1 px par
cellule de 2 px), on obtient 0,62 et 0,65 contre 0,67 et 0,71, soit −7 à −9 % par unité de surface,
sans égaliseur. Étages Haar à 1 px : −20 à −43 dB (`LAB_seance1_premier_contact.md` § 4). Avec
0,93 à 1,02 pixel capteur par pixel écran, 1 px est sous la limite d'échantillonnage, où il en
faudrait 2. Ce qui est établi : aucun gain sans égaliseur. 1 px avec un égaliseur à voisinage
(où la diaphonie domine) et les cellules anisotropes (2 × 1 px) : NOT RUN.

### 5.4 Capture 4080 × 3060 (`LAB_seanceA.md` § 3, § 5)

Au même poste :
- l'échantillonnage linéaire gagne 7,1 % (0,9079 contre 0,8476) ;
- l'information par cellule mesurée est **plus faible** (0,699 contre 0,807 bit, 16 états chacune,
  conditions non appariées) ;
- le défilement du capteur passe de 6,54 ms à 8,72 ms ;
- l'écriture soutenue n'est pas acquise (138 images perdues sur A-d8, 337 sur A-r1-main2).

En 4:3, l'écran 16:10 est limité par la largeur : au plus 4080 / 3200 = 1,275 pixel capteur par
pixel écran (+31 % sur 0,973) si l'écran remplit toute la largeur, sans marge (CALCUL). Le levier
sur l'information est compris entre × 0,87 (mesure R0) et × 1,07 (échantillonnage à poste égal) :
non tranché.

## 6. Couleur

Aucune capture avec chrominance n'existe (`meta.json` : `chroma` false pour toutes les rafales).

CALCUL prudent. Le flux YUV 4:2:0 du téléphone porte la chrominance à 1920 × 1080. À l'échelle de
F-r3, un échantillon de chrominance couvre ≈ 1 cellule de 2 px par axe, soit ≈ 1 échantillon par
cellule : la situation de la luminance pour des cellules de 1 px (§ 5.3, ≈ 0,16 bit par cellule).
Hypothèse non vérifiée : la sous-résolution 4:2:0 serait le facteur limitant de la chrominance. Le
mode de lecture du capteur (regroupement de pixels, matrice de Bayer) n'est pas documenté ici ; si
la vidéo 4K vient d'un capteur regroupé, la résolution de couleur native est du même ordre.

Deux voies :
- couleur indépendante par cellule de 2 px : deux canaux à ≈ 0,15 bit au mieux, soit ≤ +0,3 bit
  par cellule, au prix du contraste de luminance (les trois primaires binaires donnent 8 niveaux
  de luminance inégaux) ;
- couleur sur une grille de 4 px (2 × 2 cellules) : situation de la luminance à 2 px, soit ≈ 0,7 à
  0,95 bit par canal et par cellule de 4 px, ≈ +0,35 à +0,48 bit par cellule de 2 px.

Le levier va donc de × 1,0 à **≤ × 1,5** sur l'information. La borne haute ne compte pas la perte
de contraste de luminance que coûtent les cellules colorées, et suppose que le rapport signal sur
bruit de la chrominance suive (primaires de l'écran, matrice de couleur, débruitage de la
chrominance par le téléphone). Rien ne le mesure : NOT RUN.

La mesure qui trancherait ne demande pas de code nouveau, mais un essai en banc avant la séance :
- l'application du labo enregistre la chrominance (`chroma=true`, `chroma.raw` U et V entrelacés,
  `research/lab/docs/CAPTURE_ANDROID.md`), essayé seulement sur émulateur ;
- le format du labo a un mode `channels: rgb` (trois symboles par cellule, `research/lab/docs/FORMAT.md`) ;
- l'analyse du labo lit la chrominance (`vq-lab-core/src/analyze.rs`, « condition RVB »).

## 7. Synthèse

### 7.1 Leviers (`leviers.csv`, `synthese.txt`)

| Levier | Gain multiplicatif | Étiquette | Ce qui le prouverait | Développement |
|---|---|---|---|---|
| Égaliseur à voisinage (binaire), information | × 1,077 à × 1,090 (F-r2, F-r3, F-r4) | REJEU | transfert filmé avec l'égaliseur dans le produit | lot L8c, jours |
| Égaliseur + passage du code 3 au code 6, NET contre NET (ε = 10 %) | × 1,24 (inclut le changement de code) | CALCUL (table NET) | idem au code 6 ; F-r4 a déjà mesuré 1 990,5 Kio/s sans égaliseur | lot L8c, jours |
| Tenue 5, critère actuel (effacement) | × 1,15 à × 1,18 [E ≈ 10 ms] ; × 0,88 à la pire phase | CALCUL | rafale à tenue 5, ≥ 600 états | réglage, heures |
| Tenue 5, décision sur l'état dominant | × 1,17 à × 1,19 ; pire phase × 1,14 | CALCUL | idem, rejouée sans effacer les rangées mélangées | récepteur, jours |
| Tenue 5, mélanges traités | × 1,19 à × 1,20 | CALCUL | idem, décodeur à deux prises | treillis, semaines |
| Tenue 4 (30 états/s), mélanges traités | × 1,12 (pire phase) à × 1,48 | CALCUL | plusieurs rafales à tenue 4 (phases différentes), décodeur à deux prises | treillis, semaines |
| Plus de 30 états/s, récepteur linéaire | × 1,44 à × 1,65 (sur la tenue 6) | CALCUL | rafale à tenue 3, décodeur à deux prises | treillis, semaines |
| Plus de 30 états/s, borne à voisines connues | × 1,64 à × 1,99 | CALCUL (borne ; détection conjointe NOT RUN) | idem + détection conjointe | semaines à mois |
| PAM4 à 2 px, égaliseur linéaire | × 1,0 à × 1,32 (× 1,42 avec correction par cellule, H-e) | CALCUL ; mesure directe labo × 0,79 à × 1,16 | rafale PAM4 2 px et binaire jumeau, HDR coupé, rejouées avec égaliseur | nouveau format, étalonnage multiniveau, semaines |
| PAM4 à 2 px, borne à voisines connues | × 1,53 à × 1,66 | CALCUL (borne ; détection conjointe NOT RUN) | idem + détection conjointe | semaines à mois |
| PAM8 à 2 px | non tranché (modèle × 1,25, biaisé vers le bas) | - | `pam8-c2` dans la rafale P4 | nouveau format, semaines |
| Zone agrandie M = 12 / M = 6 | × 1,11 à × 1,16 / × 1,20 à × 1,29 | CALCUL (verrouillage NOT RUN) | rafales à M = 12 puis 8 : verrouillage, bandeaux, bord | paramètre existant, heures |
| Couleur (chrominance 4:2:0) | × 1,0 à ≤ × 1,5 (sans la perte de luminance) | CALCUL prudent, NOT RUN | conditions `rgb` du labo, capture `chroma=true` | format et récepteur, semaines à mois |
| Capture 4080 × 3060 | × 0,87 à × 1,07 | MESURE contradictoire + CALCUL | rafales jumelles 3840 / 4080 au même poste, ≥ 150 états | application produit, jours |
| Structures de 1 px | aucun gain sans égaliseur (−7 à −9 %) | REJEU (labo) ; avec égaliseur NOT RUN | rejeu de `bin-c1` avec égaliseur | - |

### 7.2 Plafonds (`empilement.csv`)

Utile = information × η, avec η de 0,749 (F-r3) en borne basse à 0,827 (F-r4) en borne haute.
Ces rendements ont été mesurés en binaire LDPC ; leur application au multiniveau n'est pas
démontrée. La table NET de la séance B (ε = 10 %) est une réserve de conception, pas un utile : elle
n'est plus utilisée ici.

| Étape | Information (Kio/s) | Utile (Kio/s) | Utile (Mo/s) | Étiquette |
|---|---|---|---|---|
| Mesuré F-r3 (produit, code 3, 19,978 états/s) | 2 329 | **1 745,4** | 1,79 | MESURE (utile) ; CALCUL sur GMI REJEU (information) |
| Mesuré F-r4 (produit, code 5, 19,989 états/s) | 2 408 | **1 990,5** | 2,04 | id. |
| A. Binaire, tenue 6, M = 20, égaliseur (GMI F-r3 0,944) | 2 541 | 1 904 à 2 101 | 1,95 à 2,15 | CALCUL sur REJEU |
| Borne binaire à 20 états/s, une observation par état (1 bit) | 2 692 | 2 017 à 2 225 | 2,07 à 2,28 | CALCUL |
| B. A + tenue 4, mélanges traités (bas : pire phase) | 2 859 à 3 767 | 2 142 à 3 114 | 2,19 à 3,19 | CALCUL |
| C. B + zone M = 12 | 3 176 à 4 381 | 2 380 à 3 621 | 2,44 à 3,71 | CALCUL |
| Borne binaire à 30 états/s, M = 6, une observation par état | 5 219 | 3 911 à 4 314 | 4,01 à 4,42 | CALCUL |
| D. C + PAM4 à 2 px, égaliseur linéaire | 3 176 à 5 761 | 2 380 à 4 762 | 2,44 à 4,88 | CALCUL |
| D-borne. C + PAM4, borne à voisines connues (non réalisée) | 4 850 à 7 250 | 3 635 à 5 993 | 3,72 à 6,14 | CALCUL (borne) |
| E. D + couleur | 3 176 à 8 642 | 2 380 à 7 143 | 2,44 à 7,31 | CALCUL, couleur NOT RUN |

Les gains sont multipliés comme s'ils étaient indépendants, ce qu'ils ne sont pas forcément :
- un PAM4 mélangé dans le temps donne jusqu'à 16 niveaux reçus, plus coûteux à démêler qu'un
  binaire ;
- les cellules de bord ajoutées par M = 12 sont plus faibles (déjà compté en borne basse) ;
- la borne basse de B suppose la pire phase sur toute la rafale ; sa borne haute suppose la
  meilleure moyenne de phase et le modèle de bruit le plus favorable.

### 7.3 Réponse argumentée à Q3

- **Mesuré.** Utile : 1 745,4 Kio/s sur F-r3, 1 990,5 sur F-r4 sans égaliseur (MESURE,
  `FF1_seanceB.md`). Information du produit à 20,000 états/s : 2 332 Kio/s ; avec l'égaliseur à
  voisinage : 2 541 Kio/s (CALCUL sur GMI REJEU ; 2 566 = oracle, non réalisable). Le canal à
  2 px a un rapport signal sur bruit d'une image à l'autre de 27 dB d'amplitude (21 dB en
  puissance). Le résidu vaut 19,6 dB après la table des motifs, 21,7 dB après une correction par
  cellule validée sur d'autres états (REJEU). Aucune structure de 1 px n'est exploitable sans
  égaliseur (REJEU labo).
- **Calculé.** La marge est surtout algorithmique :
  - traiter les mélanges temporels (× 1,4 à × 1,5 à 30 états/s) ;
  - égaliser du multiniveau (× 1,0 à × 1,3 en PAM4 ; bornes à × 1,5 à × 1,7) ;
  - retirer la part par cellule (déjà mesurée, § 2.3).

  Environ la moitié de la part non temporelle du résidu n'est expliquée par rien de mesuré : la
  marge « algorithmique » au-delà n'est pas démontrée. La marge spatiale est faible (× 1,11 à
  × 1,29 par la zone). La couleur n'est pas mesurée.
- **Atteignabilité sur ce couple.**
  - 3 Mo/s (2 930 Kio/s utiles) se trouve dans la moitié haute de l'étape C (égaliseur + tenue 4
    traitée + M = 12 : 2,44 à 3,71 Mo/s). Trois leviers sont nécessaires, et aucun n'a été filmé.
  - 5 Mo/s (4 883 Kio/s) n'est atteint par aucune combinaison avec un égaliseur linéaire (étape D
    haute : 4,88 Mo/s). Il faut une détection conjointe proche de la borne à voisines connues, ou
    la couleur, ou les deux, tous NOT RUN.
  - « Plusieurs Mo/s » n'est donc ni démontré ni exclu. La pente la plus courte vers 2,5 à 3 Mo/s
    passe par le récepteur (égaliseur, tenue 5 puis 4 avec mélanges traités), pas par la trame.
- **Si ces leviers échouent.** Avec ce téléphone (30 i/s en 4K, YUV 4:2:0, obturateur déroulant),
  le binaire en luminance reste vers 2 Mo/s utiles à 20 états/s. Pour aller au-delà sans compter
  sur le récepteur, il faudrait plus d'images par seconde à pleine définition (caméra 60 i/s en
  4K, ou caméra à obturateur global), ou plus de cellules échantillonnées à ≥ 2 pixels capteur
  (capteur plus défini pour un écran plus dense). Hypothèses, NOT RUN.

## 8. Limites et NOT RUN

- **Une seule rafale avec brut** (F-r3, cadrage 0,964, hors cible). Le modèle est construit et
  vérifié sur elle ; aucune validation FF1 indépendante. Le dossier `quatre_rafales/` est apparu
  pendant la correction : seules les GMI de F-r2 et F-r4 en sont exploitées (F-r1 absent). Le
  modèle de canal n'a pas été refait sur F-r2 ni F-r4 (NOT RUN : leurs bruts ne sont pas sur ce
  PC).
- La courbe de tons de FF1 (HDR coupé) n'est pas mesurée : la trame n'a qu'une rampe noir / blanc.
  La pré-distorsion supposée au § 3.2 n'a jamais été essayée.
- Bruit d'une image à l'autre : mesuré seulement en haut de la zone, majoré par la contamination de
  l'état précédent (§ 2.2) ; il contient aussi le petit bougé du recalage.
- Correction par cellule : un décalage par cellule et par bit seulement ; le gain d'une correction
  plus riche (par cellule et par motif, phase sous-pixel) n'est pas mesuré. Son effet après le
  modèle linéaire (H-e) est supposé, pas mesuré.
- Capacité M-aire : bornes gaussiennes ; détections conjointes « à voisines connues » non
  réalisées ; égalisation multiniveau aveugle NOT RUN ; codage multiniveau (BICM) NOT RUN ;
  rendement information → utile mesuré en binaire seulement.
- Confrontation au labo : HDR actif, 6 à 12 états par condition, démodulateur différent ; PAM4 et
  PAM8 à 2 px jamais rejoués avec un égaliseur (les bruts de la séance 1 sont sur la machine de
  calcul, inaccessible à ce lot).
- Temps : la fenêtre efficace E est contrainte par un CALCUL à hypothèses (sens et durée du
  balayage du panneau), pas mesurée. La phase est supposée uniforme, alors qu'elle est figée sur une
  rafale. Les poids w sont supposés connus exactement. La part fixe est modélisée par état, pas par
  cellule ni par motif. Diaphonie spatiale et mélange temporel ne sont pas traités conjointement.
  Les tenues 5 et 4 n'ont jamais été filmées avec FF1.
- Zone agrandie : détection des marqueurs, bandeaux et règles à M < 20 NOT RUN.
- Couleur : NOT RUN (aucune capture avec chrominance sur le S24+).
- Coûts de calcul (égaliseur multiniveau, treillis temporel, correction par cellule) : NOT RUN,
  sur PC comme sur le téléphone.

## 9. Ce qu'il faut filmer pour trancher

Toutes les rafales en 3840 × 2160, HDR coupé, téléphone sur support, pose 8 ms, cadrage 0,99 à
1,01, PC au repos, une étape à la fois (rapatriement différé). Volume indicatif ≈ 8,3 Mo par image
(CALCUL : 3840 × 2160 octets de luminance).

| Rafale | Conditions | Durée | Volume | Tranche |
|---|---|---|---|---|
| T5 | FF1 code 3, tenue 5 (24 états/s) | 30 s | 900 images, 7,5 Go | perte réelle à 24 états/s avec effacement et avec décision sur l'état dominant (rejeu) ; vérifie E (prédit : 0 à 13 % d'états vus seulement en mélange, 2 % à E = 10 ms) |
| T4a, T4b, T4c | FF1 code 3 (ou 2), tenue 4, trois départs séparés de quelques secondes (phases différentes) | 3 × 20 s | 1 800 images, 15 Go | dispersion de phase à 30 états/s ; matière du décodeur à deux prises |
| P4 | labo : `pam4-c2`, `pam8-c2` et `bin-c2` jumeaux (mêmes positions), puis `pam4-c3`, ≥ 150 états par condition ; niveaux pré-distordus d'après une rampe prise dans la même rafale si le format du labo le permet (sinon codes régulièrement espacés comme en séance 1) | 3 × 10 s + 10 s | 1 200 images, 10 Go | information de PAM4 et PAM8 à 2 px sur le canal de FF1, rejouée avec et sans égaliseur à voisinage |
| R17 | labo : rampe de 17 niveaux en grandes plages et à 2 px (HDR coupé) | 5 s | 150 images, 1,2 Go | courbe de tons et non-linéarité du flou à 2 px |
| M12 | FF1 code 3, tenue 6, M = 12 | 20 s | 600 images, 5 Go | verrouillage et canal des cellules de bord ajoutées |
| C1 | labo : conditions `rgb` à 2 px et 4 px, `bin-c2` témoin, capture `chroma=true` | 3 × 10 s | 900 images (≈ 12,4 Mo avec chrominance), 11 Go | information de la chrominance |

Ordre proposé :
1. T5 : réglage seul, et rejeu avec décision sur l'état dominant (développement de quelques jours) ;
2. T4 et P4 : leviers les plus gros, chacun exigeant un récepteur nouveau ;
3. R17, M12, C1.

Le volume total (≈ 50 Go) dépasse ce que le téléphone tient d'affilée sans chute d'écriture
(≈ 10 Go observés en séance 1) : rapatrier entre les groupes.

## 10. Outil, validation, régénération

- `ff1-labreplay ff1-cap` (`crates/fast/labreplay/src/ff1cap.rs`, enregistré dans `main.rs`) :
  - première passe : modèle de canal, table des motifs (`motifs.csv`), contrôle des paires ;
  - seconde passe (`--table`) : validation croisée par cellule.
- Test `tests/ff1_cap.rs` (SIMULATION) :
  - montage : vrai émetteur hors écran 1280 × 800, M = 8 ; caméra identité dégradée de façon
    connue (noir 40, gain 0,75, flou [1 2 1]/4, bruit de 1 à 4 codes selon le niveau) ; deux images
    par état ;
  - l'outil retrouve les niveaux à 1,5 code près, la diaphonie gauche et droite à 1 code près, la
    diaphonie verticale nulle, le bruit d'une image à l'autre par niveau à 25 % près et un seul état
    par image ;
  - aucun écart moyen entre les deux images d'un état ;
  - en seconde passe, aucune part par cellule (|part retirée| < 0,15), puisque la caméra simulée
    n'en a pas.
- TEST : `cargo test --release --offline` du crate `ff1-labreplay` : 9 réussis, 0 échec (les 8
  existants et le test de l'outil). `cargo clippy --all-targets` : aucun avertissement dans
  `ff1cap.rs` ni dans le test ; les 7 avertissements existants de `ff1.rs` et `ff1edge.rs`
  demeurent. `rustfmt --check` est propre sur `ff1cap.rs` et `tests/ff1_cap.rs`.
- REJEU de F-r3, deux passes (`F-r3/summary.txt`) :
  - 932 homographies identiques à celles du produit, 621 états, 932 observations, 311 paires ;
  - 1 092 320 cellules évaluées en validation croisée ;
  - les pièces de la première version (`canal.csv`, `classes.csv`, `histogrammes.csv`,
    `observations.csv`, `temps_bandes.csv`) sont reproduites octet pour octet par l'outil modifié.
- Régénération : `research/reports/data/capacite/commandes.txt`.

## 11. Corrections après relecture

R1 : relecture des chiffres ; R2 : relecture de la méthode et des conclusions.

| Constat | Gravité | Suite donnée |
|---|---|---|
| R1-1 « Borne absolue du binaire » et plafond × 1,45 au-delà de 30 états/s contredits par les pièces (σ à voisines connues > 30 bit/s) | important | Corrigé : « borne à une observation par état, ≤ 30 états/s » (Résumé 1, § 7.2) ; § 4.5 réécrit (× 1,44 à × 1,65 linéaire, × 1,64 à × 1,99 en borne) ; deux lignes ajoutées au § 7.1 ; « fermé » retiré |
| R1-2 Étape D fondée sur la borne à voisines connues sous le nom « égaliseur » | important | Corrigé : levier scindé (égaliseur linéaire × 1,0 à × 1,32 ; borne × 1,53 à × 1,66) ; lignes D et D-borne séparées ; 5 Mo/s exige la borne ou la couleur (§ 7.3) |
| R1-3 Levier égaliseur × 1,14 « utile » comparant un NET au code 6 à un utile au code 3 ; 1 991 appelé « utile prédit » ; F-r4 déjà à 1 990,5 sans égaliseur | important | Corrigé : × 1,08 à × 1,09 en information (REJEU, trois rafales) et × 1,24 NET contre NET (changement de code compris) ; F-r4 cité à l'étape A ; η pris entre 0,749 et 0,827 mesurés, table NET retirée des calculs |
| R1-4 Plage d'échelle mal recopiée | mineur | Corrigé (§ 5.2 : 0,927 à 1,024 ; 1,85 à 2,05 par axe ; 3,5 à 4,1 par cellule) ; § 5.3 aligné |
| R1-5 « Étalonné sur la GMI » | mineur | Corrigé : « vérifié sur la GMI de la même rafale, aucun paramètre ajusté » (§ 3.1, scripts) |
| R1-6 Coût de la non-linéarité (0,09 / 0,02 bit) absent des pièces | mineur | Corrigé : scénario `lineaire_sans_nl` dans `capacite_m.csv` (§ 3.2) |
| R1-7 Étiquettes : IM du labo en MESURE ; 2 329 contre 2 332 ; oracle rangé avec les récepteurs | mineur | Corrigé : « REJEU vqlab » ; 2 332 à 20,000 états/s et 2 329 à 19,978 explicités ; oracle signalé non réalisable (§ 7.3) |
| R1-8 Convention du rapport signal sur bruit non donnée | mineur | Corrigé : convention en tête et au § 2.1, valeurs en puissance ajoutées (12,3 / 13,6 / 21,2 dB) |
| R1-9 Bruit du Monte-Carlo par phase (> 1 bit), pire phase biaisée | mineur | Corrigé : estimateur sur les mêmes tirages (≤ 1 bit partout) ; dispersion sur cinq graines publiée (`temps_dispersion.csv`) ; pire phase donnée en fourchette |
| R1-10 310 / 311 images partielles, image 0 sans champ emprunté | mineur | Corrigé : image 0 exclue des moyennes (`temps.py`, colonne `champ`) ; § 1 et § 4.1 alignés |
| R1-11 Marge −0,07 / +0,16 bit issue d'un autre prédicteur | mineur | Corrigé : présentée comme transposition indicative, non validée (§ 3.4, `pam4_2px.csv`) |
| R2-1 « +15 à +39 % » non établi pour PAM4 à 2 px ; la mesure directe contient une perte | important | Corrigé : fourchette × 1,0 à × 1,3 réalisable, « non tranché » ; mesure directe × 0,79 / × 1,16 en tête du § 3.4 ; « nettement plus d'un bit » retiré |
| R2-2 Bornes basses de l'empilement optimistes (M = 12, PAM4, η) ; borne haute « génie » | important | Corrigé : M = 12 à × 1,11 en borne basse (cellules de bord), PAM4 à × 1,0, η = 0,749 en bas ; génie isolé en D-borne |
| R2-3 « Utiles » qui sont des NET (ε = 10 %) | important | Corrigé : voir R1-3 ; colonne « Utile » = information × η mesuré, mesures F-r3 et F-r4 citées telles quelles |
| R2-4 Monte-Carlo à bruit indépendant, contraire au § 2.2 ; E = 14 ms absent ; précision | important | Corrigé : second modèle de bruit (σ_t par image + σ_f par état), E = 8, 10, 12, 14 ms, dispersion publiée ; rapports à deux décimales au plus, fourchettes sur les deux modèles |
| R2-5 Tenue 5 annoncée « réglage, heures » alors que le gain suppose le traitement | important | Corrigé : trois lignes (effacement : × 1,15 à × 1,18, pire × 0,88 ; état dominant : × 1,17 à × 1,19 ; traitement : × 1,19 à × 1,20) ; ordre du § 9 revu |
| R2-6 Part fixe présentée comme récupérable ; σ_t mesuré sur des paires contaminées | important | Traité par deux REJEU nouveaux. Validation croisée par cellule (§ 2.3) : 34 % et 63 % de la part non temporelle récupérés, le reste non démontré. Contrôle des paires (§ 2.2) : l'écart de −3 codes et une partie de σ_t viennent de l'état précédent ; σ_t propre 2,0 à 3,1 codes. Formulations corrigées |
| R2-7 PAM8 à 2 px écarté par un modèle biaisé contre lui | important | Corrigé : « non tranché » (§ 3.4, § 7.1) ; `pam8-c2` ajouté à la rafale P4 |
| R2-8 Borne de 1 bit par image non absolue ; « fermé » au-delà de 30 états/s | mineur | Corrigé avec R1-1 |
| R2-9 « Sans traitement, perd tout » : effacement à 95 % ; pas de décision sur l'état dominant ; ρ entre rangées | mineur | Corrigé : récepteur « dominant » ajouté au CALCUL (§ 4.4) ; formulation « avec le critère des rangées propres » ; ρ discuté (§ 4.3) |
| R2-10 E contraignable à partir des données | mineur | Fait : CALCUL du § 4.2 (E ≈ 9,2 à 10,7 ms, hypothèses énoncées) ; valeurs à E = 10 ms entre crochets |
| R2-11 1 px déclaré « fermé » sur une mesure sans égaliseur | mineur | Corrigé : « aucun gain sans égaliseur (−7 à −9 %) ; avec égaliseur et 2 × 1 px : NOT RUN » (§ 5.3, § 7.1) ; « pas en résolution » retiré |
| R2-12 Phrase sur la matrice de Bayer sans preuve ; borne × 1,5 sans perte de luminance | mineur | Corrigé : présentée comme hypothèse ; « ≤ × 1,5, sans compter la perte de contraste de luminance » (§ 6, § 7.1) |
