# Piste (3) et super-blocs : mesures préliminaires par rejeu, sans rien filmer

Date : 2026-12-05. Réponse à la section 7.3 de `research/reports/ANTERIORITE_multipriorite.md` (mesures
légères 1 à 4), dans le cadre de la directive du 2026-12-05 (`docs/DIRECTIVE_2026-12-05.md`, point B :
« Ne suppose pas que cette approche sera supérieure. Mesure-la. »). Pièces :
`research/reports/data/architectures_prelim/` (scripts, CSV, textes). Outil : `ff1-labreplay ff1-blocs`
(`crates/fast/labreplay/src/ff1blocs.rs`, test `crates/fast/labreplay/tests/ff1_blocs.rs`). Dossier de
travail hors dépôt : `D:/dev/VORQALUX/work/q123/prelim/`.

Étiquettes : **REJEU** (recalcul hors ligne sur la capture réelle F-r3), **REJEU NON VALIDÉ** (même
capture réduite numériquement pour émuler un récepteur moins défini : aucune capture directe à ces
définitions n'existe), **TEST**, **CALCUL**, **HYPOTHÈSE**, **NOT RUN**. Aucune durée de calcul n'est
publiée comme résultat. Le téléphone n'a pas servi ; rien n'a été affiché ni filmé.

## 0. Résumé

1. **Méthode.** La rafale F-r3 affiche des cellules binaires indépendantes et équiprobables. On
   conditionne après coup sur le motif émis : parmi les blocs alignés 2 × 2, 3 × 3 et 4 × 4 de la
   grille, ceux dont le poids émis est 1 ou 3 se comportent, au voisinage près, comme des mots de la
   piste (3), ceux de poids 0 ou 4 comme des super-blocs. Sept récepteurs : la capture 4K d'origine
   (fort, REJEU) et six récepteurs faibles émulés (÷1,5, ÷2, ÷3, flou ajouté 0 ou 0,8 px, REJEU NON
   VALIDÉ). 200 états par récepteur (194 à ÷3 avec flou), 37 à 52 millions de blocs 2 × 2 chacun.
2. **Contrôles.** L'information par cellule du binaire libre redonne les chiffres déjà publiés sur
   les mêmes 300 images (0,8687 contre 0,869 à ÷1 ; 0,7042 contre 0,704 à ÷1,5 ; 0,5375 contre 0,537
   à ÷2 ; 0,3348 contre 0,335 et 0,2032 contre 0,203 avec flou ; `MULTIRECEPTEURS_preuves.md` §4.2).
   Sur un canal synthétique propre, l'outil retrouve 1 bit de classe et 2 bits d'arrangement par bloc
   {1,3} (TEST).
3. **Récepteur fort (REJEU).** La piste (3) 2 × 2 {1,3} porte 0,720 bit par cellule contre 0,869 au
   binaire libre avec les valeurs souples du produit (−17 %), et 0,715 contre 0,936 avec un
   détecteur conjoint par bloc (−24 %). Le plafond théorique de l'alphabet est 0,75. Les 2 bits
   d'arrangement passent presque entiers (0,474 bit par cellule sur 0,5).
4. **Bit de densité (REJEU NON VALIDÉ).** Lu sur la seule moyenne du bloc 2 × 2, il garde 0,93 bit
   par bloc jusqu'à ÷2 sans flou, 0,62 à ÷2 avec 0,8 px de flou, 0,31 à ÷3 avec flou. Le super-bloc
   {0,4} garde 0,96 à ÷2 avec flou et 0,71 à ÷3 avec flou. La parité (OnionCode) s'effondre : 0,55 bit
   par bloc au récepteur fort, 0,001 à ÷3 avec flou.
5. **Le gain de la piste (3) pour le récepteur faible dépend du détecteur.** Avec les LLR par
   cellule du produit, la piste (3) donne au faible plus que le binaire libre (+6 % à ÷2 sans flou,
   +17 % à ÷2 avec flou, +18 % à ÷3 avec flou). Avec un détecteur gaussien conjoint par bloc 2 × 2, le
   binaire libre la dépasse à tous les récepteurs sauf le plus faible (÷3 avec flou : 0,096 contre
   0,090 bit par cellule, +6 %) ; dans ce cas, le partage de surface entre binaire libre et
   super-blocs donne au récepteur fort 0,77 à 0,90 bit par cellule pour le même débit faible, contre
   0,72 pour la piste (3) (CALCUL sur ces mesures).
6. **Le calcul idéalisé du §4.2 de l'antériorité tient sur ces données** pour la moyenne de bloc :
   écart de 0,00 à 0,05 bit par bloc pour la piste (3) et les super-blocs, de 0,01 à 0,16 bit pour le
   binaire i.i.d. (le modèle à bruit unique sous-estime le récepteur fort). Sa conclusion qualitative
   est confirmée à six récepteurs sur sept : la couche de densité n'apporte pas plus d'information au
   récepteur qui ne lit que la moyenne. Exception : ÷3 avec flou, où elle apporte 0,311 contre 0,295
   bit par bloc (+6 %).
7. **Cas le plus sensible au flou : la cellule minoritaire, surtout noire.** Au récepteur fort, une
   noire seule dans un bloc 2 × 2 blanc est lue fausse 24,3 % du temps, une blanche dans un bloc noir
   5,9 %, contre 4,4 % en moyenne. Une noire isolée au sens strict (huit voisines blanches) est lue
   fausse 82,5 % du temps, une blanche isolée 31,6 %. À ÷1,5 sans flou, ces deux taux passent à
   99,6 % et 90,9 %. L'étalonnage du produit leur donne des LLR faux et confiants.
8. **Décision proposée.** Ne pas prioriser la piste (3) comme couche d'un signal à deux récepteurs.
   Elle coûte 17 à 24 % au récepteur fort, et ce qu'elle rapporte au faible, un meilleur détecteur
   du binaire libre ou le partage de surface avec des super-blocs le rapporte aussi.
   Garder comme références à filmer le binaire libre (codes 0 et 1) et une zone de super-blocs
   (piste 4). Ces conclusions viennent d'une seule rafale et de récepteurs émulés : seule la séance
   multi-modes prévue peut les confirmer.

## 1. Données, outil, contrôles

### 1.1 Données

| Élément | Valeur | Source |
|---|---|---|
| Rafale | F-r3, séance B : code 3, tenue 6 (20 états/s), `f30m.bin`, 3840 × 2160, cadrage 0,964 | `STATUS.md`, `FF1_seanceB.md` |
| Plage | 300 premières images (200 états), copiées puis supprimées | `prelim.sh` |
| Grille | 1400 × 800 cellules de 2 px, 1 102 500 cellules de données | `resumes_outil.txt` |
| Bits affichés | régénérés depuis le fichier et le journal de l'émetteur (`ff1ref.rs`) | outil |
| Récepteur fort | capture d'origine | REJEU |
| Récepteurs faibles | `vqlab downscale` ÷1,5 (2560 × 1440), ÷2 (1920 × 1080), ÷3 (1280 × 720), flou ajouté σ = 0 ou 0,8 px de sortie, bruit 1 code, graine 1, courbe sRGB supposée | REJEU NON VALIDÉ |

Noms des récepteurs dans les pièces : `x1`, `x1.5_s0`, `x2_s0`, `x3_s0`, `x1.5_s0.8`, `x2_s0.8`,
`x3_s0.8`.

| Récepteur | États évalués | Erreur dure moyenne | Blocs 2 × 2 valides |
|---|---|---|---|
| x1 | 200 | 4,37 % | 52 192 350 |
| x1.5_s0 | 200 | 9,65 % | 52 217 550 |
| x2_s0 | 200 | 15,05 % | 52 070 900 |
| x3_s0 | 200 | 26,59 % | 51 699 725 |
| x1.5_s0.8 | 200 | 22,33 % | 51 767 275 |
| x2_s0.8 | 200 | 28,09 % | 48 625 150 |
| x3_s0.8 | 194 (6 écartés, erreur > 45 %) | 35,70 % | 37 440 200 |

(`recepteurs.csv`.) Les blocs écartés contiennent un pilote ou une cellule non observée.

### 1.2 Ce que mesure `ff1-blocs`

La chaîne est celle de `ff1-edge` et `ff1-cap` : récepteur du produit (`Ff1Receiver`, réglages de
`vorqalux fast-decode`), état assemblé par moyenne des observations, valeurs souples du produit
(après son égalisation locale par pilotes). Pour chaque bloc aligné de côté n :

- **moyenne m** des valeurs souples des n² cellules, soit ce que lirait un récepteur qui intègre le
  bloc. Histogrammes par poids émis (256 cases sur [−1,5 ; 2,5)), puis information mutuelle entre la
  classe de poids et m, avec une loi uniforme sur les mots de l'alphabet. Quatre variantes :
  `global` ; `zone8x5` (conditionnée par la zone de l'écran) ; `anneau_connu` (conditionnée par le
  nombre de blanches de l'anneau de cellules qui touche le bloc : borne « voisins connus ») ;
  `voisins_dans_W` (seuls les blocs dont les quatre blocs voisins ont aussi un poids dans
  l'alphabet).
- **LLR par cellule**, de deux sources : l'étalonnage du produit (aveugle, `a-hist64x2-w8`, pilotes
  et bourrage du code 3) et un étalonnage oracle 8 × 5 (table apprise sur toutes les cellules de
  l'état, borne de l'étalonnage). Avec la métrique produit des LLR, on obtient l'information sur le
  mot, sur la classe et, par différence exacte, sur l'arrangement à classe connue. Le calcul passe
  par le polynôme des poids (fonctions symétriques élémentaires, `ANTERIORITE` §3.2, lecture 8). Ce
  décodeur suppose les cellules indépendantes : il est désadapté, donc une borne basse réalisable. La
  même sortie donne le binaire libre sur les mêmes blocs (somme des GMI par cellule).
- **Détecteur gaussien conjoint par bloc 2 × 2** : un modèle par mot (16 mots, moyenne et covariance
  des quatre valeurs souples, par zone 8 × 5), appris de façon séquentielle. Chaque état est évalué
  avec le modèle appris sur les états précédents, après 8 états d'apprentissage seul. Le modèle tient
  compte de la diaphonie interne au bloc ; les voisins hors du bloc restent du bruit. C'est aussi une
  borne basse, mais apprise sur les bits émis : un récepteur réel devrait l'apprendre sur des pilotes
  (HYPOTHÈSE de réalisabilité).
- **Minoritaires (2 × 2)** : cellule minoritaire d'un bloc de poids 1 ou 3, cellule isolée au sens
  strict (huit voisines de l'autre couleur), erreur de position de la minoritaire à classe connue
  (décision dure sur les valeurs souples).

Alphabets évalués (classes séparées par « | ») : 2 × 2 libre, {1|3} (piste 3), {0|4} (super), parité
{0+2+4|1+3} (OnionCode), {0+1|3+4} (O3) ; 3 × 3 libre, seuil {0-4|5-9}, {1|8}, {2|7}, {3|6}, {0|9} ;
4 × 4 libre, {2|14}, {4|12}, {6|10}, {7|9}, {0|16}.

### 1.3 Contrôles

- **REJEU de référence.** Information par cellule du binaire libre (LLR du produit, GMI à s = 1),
  comparée au §4.2 de `MULTIRECEPTEURS_preuves.md` (mêmes 300 images, même étalonnage) : 0,8687 /
  0,869 (÷1), 0,7042 / 0,704 (÷1,5), 0,5375 / 0,537 (÷2), 0,3348 / 0,335 (÷1,5, σ 0,8), 0,2032 /
  0,203 (÷2, σ 0,8) (`info_llr.csv`, alphabet `libre`). L'erreur dure à ÷1 (4,37 %) est celle du
  diagnostic de F-r3 sur toute la rafale (4,40 %).
- **TEST** (`tests/ff1_blocs.rs`, émetteur réel hors écran, caméra synthétique peu dégradée, cellules
  de 8 px) : identité exacte « mot, alphabet libre = somme des GMI par cellule » (écart < 10⁻⁵) ; 1 bit
  de classe et 2 bits d'arrangement par bloc {1,3} (à 0,03 et 0,1 près) avec les trois estimateurs ;
  arrangement nul pour les super-blocs ; moyennes croissantes avec le poids ; position de la
  minoritaire juste à plus de 98 %.
- **Identité du binaire.** Les rejeux ont tourné avec le binaire de SHA-256 9f3e3d81… ; le binaire
  final (f2bbc87f…, mise en forme et un alias de type en plus) redonne octet pour octet les huit CSV
  du récepteur fort, rejoué directement sur le brut (`resumes_outil.txt`).

## 2. Moyenne de bloc selon le poids émis (mesure 7.3.1)

### 2.1 Distributions (2 × 2)

Moyenne et écart-type de m par poids émis (`moyennes_poids.csv` ; histogrammes complets :
`hist_2x2.csv`). Unité : valeur souple du produit (0 noir, 1 blanc, après égalisation locale).

| Récepteur | w = 0 | w = 1 | w = 2 | w = 3 | w = 4 |
|---|---|---|---|---|---|
| x1 | −0,342 ± 0,219 | 0,139 ± 0,164 | 0,537 ± 0,133 | 0,860 ± 0,097 | 1,089 ± 0,069 |
| x1.5_s0 | −0,510 ± 0,305 | 0,066 ± 0,233 | 0,548 ± 0,191 | 0,928 ± 0,137 | 1,188 ± 0,096 |
| x2_s0 | −0,632 ± 0,379 | 0,014 ± 0,288 | 0,554 ± 0,237 | 0,979 ± 0,179 | 1,269 ± 0,143 |
| x3_s0 | −0,930 ± 0,678 | −0,122 ± 0,551 | 0,562 ± 0,468 | 1,108 ± 0,386 | 1,494 ± 0,327 |
| x1.5_s0.8 | −0,850 ± 0,568 | −0,102 ± 0,454 | 0,556 ± 0,379 | 1,089 ± 0,300 | 1,464 ± 0,242 |
| x2_s0.8 | −1,017 ± 0,789 | −0,198 ± 0,664 | 0,551 ± 0,572 | 1,178 ± 0,482 | 1,635 ± 0,416 |
| x3_s0.8 | −1,191 ± 1,345 | −0,317 ± 1,218 | 0,532 ± 1,116 | 1,278 ± 1,022 | 1,854 ± 0,958 |

Lecture : la moyenne n'est pas linéaire en le poids. L'écart entre poids voisins diminue vers le
blanc (au récepteur fort : 0,48, 0,40, 0,32, 0,23). C'est la compression déjà mesurée au § 2.1 de
`CAPACITE_budget.md` (une voisine pèse environ trois fois moins sur une cellule blanche). La
dispersion est plus grande du côté noir. Aux récepteurs faibles, l'égalisation locale du produit
étire l'échelle (moyennes hors de [0 ; 1]) sans séparer davantage les classes.

### 2.2 Marges de décision entre classes (moyenne de bloc)

d′ = écart des moyennes de classe / écart-type quadratique moyen ; erreur au meilleur seuil, à
probabilités de classe égales (`marges.csv`, variante `classes`).

| Récepteur | {1,3} d′ | {1,3} erreur | {0,4} d′ | {0,4} erreur | 3 × 3 seuil d′ | 3 × 3 seuil erreur | 4 × 4 {6,10} d′ | 4 × 4 {6,10} erreur | 4 × 4 {7,9} d′ | 4 × 4 {7,9} erreur |
|---|---|---|---|---|---|---|---|---|---|---|
| x1 | 5,37 | 0,37 % | 8,82 | 0,019 % | 2,38 | 6,7 % | 5,73 | 0,15 % | 3,04 | 4,6 % |
| x1.5_s0 | 4,51 | 0,89 % | 7,57 | 0,001 % | 2,29 | 9,7 % | 5,15 | 0,37 % | 2,65 | 8,5 % |
| x2_s0 | 4,02 | 1,86 % | 6,81 | 0,006 % | 2,23 | 10,8 % | 4,87 | 0,55 % | 2,50 | 9,9 % |
| x3_s0 | 2,63 | 8,6 % | 5,31 | 0,59 % | 1,98 | 14,9 % | 3,73 | 2,4 % | 1,90 | 16,0 % |
| x1.5_s0.8 | 3,10 | 5,4 % | 5,96 | 0,083 % | 2,11 | 13,3 % | 4,26 | 1,3 % | 2,17 | 13,5 % |
| x2_s0.8 | 2,43 | 11,1 % | 5,04 | 1,0 % | 1,97 | 15,8 % | 3,71 | 2,7 % | 1,88 | 16,8 % |
| x3_s0.8 | 1,53 | 22,5 % | 3,22 | 7,8 % | 1,55 | 22,4 % | 2,76 | 8,1 % | 1,36 | 23,9 % |

Lecture :
- Le rapport des d′ entre super-blocs et piste (3) vaut 1,64 au récepteur fort et 2,11 au plus
  faible. Le CALCUL idéalisé (§ 3.2 de l'antériorité : écart de lecture 1 contre 0,5) donne 2
  (6 dB).
- À marge nominale égale (Δw/n = 0,5), le 2 × 2 {1,3} est un peu moins séparé que le 4 × 4 {4,12} :
  au récepteur fort, 0,37 % d'erreur contre 0,004 % pour {4,12} (`marges.csv`). Le {4,12} lit
  pourtant 8 × 8 px d'écran au lieu de 4 × 4.
- {7,9} en 4 × 4 et le seuil 3 × 3 n'ont pas de marge utilisable comme couche robuste : 4,6 % et
  6,7 % d'erreur dès le récepteur fort.
- Réserve : aux récepteurs faibles, les super-blocs 3 × 3 et 4 × 4 noirs sortent par le bas de la
  plage des histogrammes (moyenne < −1,5). Leurs d′ dans `marges.csv` ne sont donc pas exploitables.
  Le 2 × 2 l'est encore, avec une faible part de masse coupée à ÷3 avec flou.

### 2.3 Information entre la classe de poids et la moyenne du bloc

Bits par bloc (`info_moyenne.csv`) ; le maximum est 1 bit pour un alphabet à deux classes
équiprobables, 2,03 bits pour le compte d'un 2 × 2 libre.

| Récepteur | libre (compte) | {1,3} | {0,4} | parité | O3 {0+1|3+4} | 3 × 3 seuil | 4 × 4 {6,10} | 4 × 4 {7,9} | 4 × 4 {4,12} |
|---|---|---|---|---|---|---|---|---|---|
| x1 | 1,553 | 0,982 | 0,998 | 0,546 | 0,985 | 0,754 | 0,993 | 0,807 | 1,000 |
| x1.5_s0 | 1,310 | 0,963 | 1,000 | 0,329 | 0,970 | 0,678 | 0,984 | 0,694 | 1,000 |
| x2_s0 | 1,165 | 0,927 | 1,000 | 0,229 | 0,941 | 0,646 | 0,977 | 0,650 | 1,000 |
| x3_s0 | 0,720 | 0,690 | 0,968 | 0,042 | 0,744 | 0,524 | 0,902 | 0,477 | 0,993 |
| x1.5_s0.8 | 0,878 | 0,802 | 0,996 | 0,082 | 0,840 | 0,578 | 0,947 | 0,549 | 1,000 |
| x2_s0.8 | 0,626 | 0,620 | 0,957 | 0,023 | 0,684 | 0,503 | 0,894 | 0,458 | 0,998 |
| x3_s0.8 | 0,295 | 0,311 | 0,706 | 0,001 | 0,380 | 0,323 | 0,694 | 0,280 | 0,955 |

Variantes (même fichier) :
- `zone8x5` ajoute au plus 0,13 bit au compte libre (4 × 4, récepteur fort ; 0,09 en 2 × 2), 0,08 à
  la parité, moins de 0,02 aux autres alphabets à deux classes (moins de 0,006 pour {1,3} et
  {0,4}). L'égalisation locale du produit retire déjà l'essentiel des différences entre zones.
- `anneau_connu` relève fortement l'information quand les voisins brouillent la lecture. Au
  récepteur le plus faible, le compte libre passe de 0,295 à 0,618 bit, {1,3} de 0,311 à 0,616, {0,4}
  de 0,706 à 0,895. Une grande part de la dispersion de m vient donc des cellules voisines émises,
  qui sont déterministes une fois les bits connus. Qu'un décodeur conjoint réel en récupère une part
  est une HYPOTHÈSE.
- `voisins_dans_W` (quatre blocs voisins dans l'alphabet, comme dans une vraie émission de la
  piste 3) : pour {1,3}, de 1,16 à 1,63 million de blocs, l'information change de moins de 0,011 bit
  (0,300 contre 0,311 au plus faible). Pour {0,4}, il n'y a que 1 150 à 1 601 blocs, donc
  l'estimation est biaisée vers le haut avec 256 cases. Elle donne pourtant moins que sans contrainte
  aux récepteurs faibles (0,570 contre 0,706 au plus faible) : les voisins opposés d'un super-bloc
  bordé de super-blocs ont des côtés de deux cellules. Ce chiffre est indicatif.
- La **parité** (bit prioritaire d'OnionCode) ne résiste à aucune dégradation : 0,546 bit par bloc
  au récepteur fort, 0,001 au plus faible. Cela confirme le point 1 du § 8 de l'antériorité, sur
  données réelles.

## 3. Information de l'arrangement par cellule (mesure 7.3.2)

### 3.1 Bloc 2 × 2 {1,3} contre binaire libre

Bits par cellule. « mot » = classe + arrangement ; « libre, mêmes blocs » = GMI par cellule du
binaire libre sur les cellules des blocs {1,3} ; maxima : mot 0,75, classe 0,25, arrangement 0,5
(`info_llr.csv`, sous-ensemble `tous`).

| Récepteur | LLR du produit : mot | classe | arrangement | libre, mêmes blocs | libre, tous blocs | Gaussien par bloc : mot {1,3} | classe | arrangement | libre (gaussien) |
|---|---|---|---|---|---|---|---|---|---|
| x1 | 0,7195 | 0,2458 | 0,4736 | 0,8546 | 0,8687 | 0,7154 | 0,2413 | 0,4740 | 0,9361 |
| x1.5_s0 | 0,6891 | 0,2424 | 0,4467 | 0,6785 | 0,7042 | 0,7028 | 0,2437 | 0,4591 | 0,8599 |
| x2_s0 | 0,5675 | 0,2274 | 0,3401 | 0,5205 | 0,5375 | 0,5767 | 0,2336 | 0,3431 | 0,6658 |
| x3_s0 | 0,2731 | 0,1622 | 0,1109 | 0,2388 | 0,2418 | 0,2805 | 0,1645 | 0,1160 | 0,2859 |
| x1.5_s0.8 | 0,3866 | 0,1915 | 0,1951 | 0,3249 | 0,3348 | 0,4165 | 0,1986 | 0,2179 | 0,4362 |
| x2_s0.8 | 0,2380 | 0,1482 | 0,0898 | 0,2065 | 0,2032 | 0,2586 | 0,1486 | 0,1101 | 0,2592 |
| x3_s0.8 | 0,0950 | 0,0757 | 0,0192 | 0,0884 | 0,0804 | 0,0956 | 0,0690 | 0,0266 | 0,0904 |

L'étalonnage oracle 8 × 5 ajoute 0,003 à 0,02 bit par cellule (même fichier, `llr_oracle8x5`) : la
qualité de l'étalonnage n'explique pas les écarts ci-dessous.

Lecture :
1. **Récepteur fort.** L'arrangement passe presque entier : 0,474 bit par cellule sur 0,5. Mais le
   mot {1,3} (0,72) reste sous le binaire libre (0,869 par cellule, 0,936 avec le détecteur
   conjoint). Le coût mesuré est de 17 % (LLR du produit) à 24 % (détecteur conjoint), contre 25 % en
   théorie à canal parfait.
2. **Récepteurs faibles, LLR par cellule.** La contrainte {1,3} aide un décodeur qui traite chaque
   cellule seule. Le mot {1,3} dépasse le binaire libre à partir de ÷2 (0,568 contre 0,538 à ÷2
   sans flou ; 0,387 contre 0,335 à ÷1,5 avec flou). C'est sur ce détecteur que la piste (3)
   semble avantageuse.
3. **Récepteurs faibles, détecteur conjoint par bloc.** Le même gain revient au binaire libre dès
   qu'on modélise la diaphonie interne au bloc : 0,860 contre 0,703 à ÷1,5, 0,666 contre 0,577 à ÷2,
   0,436 contre 0,417 à ÷1,5 avec flou. Il y a égalité à ÷2 avec flou (0,2592 contre 0,2586). La
   piste (3) ne passe devant qu'au récepteur le plus faible (0,0956 contre 0,0904).
4. **L'arrangement s'efface vite.** À ÷2 avec flou, il ne porte plus que 0,09 à 0,11 bit par
   cellule, et 0,02 à 0,03 au plus faible. L'essentiel de ce qui reste au faible est le bit de
   densité (classe).
5. **Voisinage contraint.** Restreindre aux blocs dont les quatre voisins sont aussi {1,3} change le
   mot de moins de 0,004 bit par cellule à tous les récepteurs, avec les deux estimateurs. L'écart
   est négatif aux récepteurs flous (−0,0019 à −0,0038) (`info_llr.csv`, `voisins_dans_W`).

### 3.2 Blocs 3 × 3 et 4 × 4 (LLR du produit)

| Récepteur | 4 × 4 {6,10} mot | classe | 4 × 4 {7,9} mot | classe | 4 × 4 {4,12} mot | classe | 3 × 3 {2,7} mot | classe |
|---|---|---|---|---|---|---|---|---|
| x1 | 0,811 | 0,062 | 0,834 | 0,056 | 0,690 | 0,062 | 0,648 | 0,111 |
| x2_s0 | 0,562 | 0,060 | 0,558 | 0,038 | 0,484 | 0,062 | 0,481 | 0,111 |
| x2_s0.8 | 0,230 | 0,053 | 0,218 | 0,024 | 0,171 | 0,062 | 0,202 | 0,109 |
| x3_s0.8 | 0,094 | 0,041 | 0,080 | 0,015 | 0,083 | 0,060 | 0,114 | 0,093 |

Maxima par cellule : {6,10} 0,873 ; {7,9} 0,905 ; {4,12} 0,739 ; {2,7} 0,686 ; classe 1/16 = 0,0625
(4 × 4), 1/9 = 0,111 (3 × 3). Au récepteur fort, {6,10} coûte 6,6 % au binaire libre (0,811 contre
0,869), soit moins que le 2 × 2 {1,3}. Sa couche de densité ne porte toutefois que 1 bit pour 16
cellules. Le 4 × 4 {4,12} garde sa classe presque entière jusqu'au plus faible (0,060 sur 0,0625).

## 4. Cellule minoritaire isolée (mesure 7.3.4)

Erreur dure (valeur souple ≥ 0,5 contre bit émis) par catégorie de cellules (`minoritaires.csv`).
« Position » : position de la cellule minoritaire mal choisie à classe connue (hasard : 75 %).

| Récepteur | toutes | blanche minoritaire (w = 1) | noire minoritaire (w = 3) | majoritaires w = 1 / w = 3 | blanche isolée (8 voisines noires) | noire isolée (8 voisines blanches) | position, w = 1 / w = 3 |
|---|---|---|---|---|---|---|---|
| x1 | 4,37 % | 5,90 % | 24,29 % | 2,39 % / 0,38 % | 31,6 % | 82,5 % | 2,19 % / 2,22 % |
| x1.5_s0 | 9,65 % | 19,91 % | 46,95 % | 4,04 % / 0,63 % | 90,9 % | 99,6 % | 4,05 % / 4,65 % |
| x2_s0 | 15,05 % | 35,55 % | 56,95 % | 7,42 % / 1,99 % | 97,6 % | 99,8 % | 16,0 % / 17,4 % |
| x3_s0 | 26,59 % | 60,83 % | 71,62 % | 15,76 % / 8,85 % | 99,9 % | 99,8 % | 45,5 % / 46,5 % |
| x1.5_s0.8 | 22,32 % | 56,38 % | 70,97 % | 11,03 % / 5,09 % | 100,0 % | 100,0 % | 30,9 % / 32,0 % |
| x2_s0.8 | 28,07 % | 65,26 % | 74,81 % | 15,84 % / 9,74 % | 99,9 % | 99,9 % | 45,6 % / 46,5 % |
| x3_s0.8 | 35,65 % | 67,39 % | 73,24 % | 25,41 % / 20,11 % | 99,1 % | 98,9 % | 61,4 % / 61,9 % |

Effectifs : 13 millions de cellules par catégorie minoritaire, 0,29 à 0,41 million de cellules
isolées par récepteur. Histogrammes des valeurs souples : `hist_minoritaires.csv` (dans le dossier
de travail seulement, voir § 8).

Lecture :
1. **La cellule noire entourée de blanc est la configuration la plus fragile.** Au récepteur fort,
   elle est déjà fausse 4 fois sur 5 lorsqu'elle est isolée. C'est l'asymétrie noir / blanc de la
   diaphonie (§ 2.1 de `CAPACITE_budget.md`). Dès ÷1,5, toute cellule isolée est lue de la couleur
   de son entourage.
2. **Les LLR du produit sont faux et confiants sur ces cellules.** La GMI par catégorie est négative
   (−0,92 et −0,89 au récepteur fort, environ −3 à ÷1,5 ; `minoritaires.csv`). L'étalonnage par
   histogramme ignore le voisinage. L'égaliseur à voisinage (`FF1_bord_gauche.md` § 10) vise ce cas ;
   il n'est pas appliqué ici (NOT RUN).
3. **Pour la piste (3), l'arrangement survit mieux que la cellule seule.** À ÷2 sans flou, la noire
   minoritaire est fausse 57 % du temps, mais sa position est retrouvée 83 à 84 % du temps par
   comparaison des quatre valeurs du bloc. La lecture relative à l'intérieur du bloc compense en
   partie le biais. Au plus faible, la position n'est plus retrouvée qu'à 39 %.

## 5. Test du calcul idéalisé de l'antériorité (mesure 7.3.3)

### 5.1 Information du récepteur qui ne lit que la moyenne du bloc 2 × 2

Trois entrées : binaire i.i.d. (compte binomial), piste (3) {1,3}, super-blocs {0,4} (`modele_ideal.csv`).
- « Mesure » : information des histogrammes, variante `global` (REJEU / REJEU NON VALIDÉ).
- « Modèle (a) » : le modèle du § 4.2 de l'antériorité, moyenne linéaire en le compte et bruit
  gaussien unique, étalonné sur les mêmes données (pente par régression, bruit = écart quadratique
  autour de la droite sous la loi binomiale) (CALCUL).
- « Modèle (b) » : gaussiennes de moyennes et écarts-types mesurés par poids (CALCUL).

| Récepteur | RSB par compte | i.i.d. mesure | (a) | (b) | {1,3} mesure | (a) | (b) | {0,4} mesure | (a) | (b) |
|---|---|---|---|---|---|---|---|---|---|---|
| x1 | 2,45 | 1,553 | 1,392 | 1,509 | 0,982 | 0,972 | 0,988 | 0,998 | 1,000 | 1,000 |
| x1.5_s0 | 2,07 | 1,310 | 1,197 | 1,295 | 0,963 | 0,927 | 0,960 | 1,000 | 1,000 | 1,000 |
| x2_s0 | 1,87 | 1,165 | 1,082 | 1,155 | 0,927 | 0,885 | 0,923 | 1,000 | 1,000 | 0,999 |
| x3_s0 | 1,25 | 0,720 | 0,678 | 0,703 | 0,690 | 0,638 | 0,671 | 0,968 | 0,975 | 0,967 |
| x1.5_s0.8 | 1,48 | 0,878 | 0,834 | 0,872 | 0,802 | 0,751 | 0,791 | 0,996 | 0,994 | 0,991 |
| x2_s0.8 | 1,15 | 0,626 | 0,605 | 0,622 | 0,620 | 0,578 | 0,610 | 0,957 | 0,957 | 0,944 |
| x3_s0.8 | 0,69 | 0,295 | 0,281 | 0,287 | 0,311 | 0,280 | 0,297 | 0,706 | 0,706 | 0,676 |

### 5.2 Verdict sur le modèle idéalisé

- **Le modèle tient quantitativement à quelques centièmes près pour les deux alphabets à deux
  classes.** Écart mesure − (a) : de −0,007 à +0,052 bit par bloc pour {1,3} et {0,4}. Pour le
  binaire i.i.d., l'écart va de +0,014 à +0,161 : le bruit unique sous-estime le récepteur fort, dont
  le bruit est plus faible du côté blanc. Le modèle (b), qui garde les écarts-types mesurés par
  poids, revient à moins de 0,044 bit de la mesure partout, et à moins de 0,031 pour les deux
  alphabets à deux classes (CALCUL, `modele_ideal.csv`).
- **Conclusion qualitative du § 4.2 confirmée à six récepteurs sur sept.** Le récepteur qui ne lit
  que la moyenne reçoit autant ou plus d'information du binaire i.i.d. que de la couche de densité
  {1,3}. Exception : ÷3 avec flou, où {1,3} donne 0,311 contre 0,295 (+6 %). Le modèle (a) y prédit
  l'égalité (0,280 contre 0,281).
- **Super-blocs.** Le rapport super / i.i.d. vaut 2,40 au plus faible (modèle (a) : 2,51). Ce
  récepteur n'est pas encore dans le régime de faible RSB où le modèle donne 4. La colonne
  `approx_faible_rsb_bits` de `modele_ideal.csv` dépasse 1 bit partout sauf au plus faible : elle ne
  vaut pas à ces RSB.

### 5.3 Piste (3) face au partage de surface (CALCUL sur les mesures du § 3)

Pour chaque récepteur faible, on garde le même débit d'information pour le faible et on compare le
récepteur fort de la piste (3) à celui d'un partage de surface entre binaire libre et super-blocs
{0,4}. C'est la droite de référence du § 7.1 de l'antériorité. Les informations sont par cellule
(`partage.csv`).

| Récepteur faible | Estimateur | faible : libre / {1,3} / {0,4} | fort, piste (3) | fort, partage au même débit faible | Verdict |
|---|---|---|---|---|---|
| x1.5_s0 | gaussien | 0,860 / 0,703 / 0,250 | 0,715 | 0,936 (libre seul) | libre domine |
| x2_s0 | gaussien | 0,666 / 0,577 / 0,249 | 0,715 | 0,936 (libre seul) | libre domine |
| x2_s0 | LLR du produit | 0,538 / 0,568 / 0,250 | 0,720 | sans objet | {1,3} au-dessus des deux alphabets purs |
| x2_s0.8 | gaussien | 0,2592 / 0,2586 / 0,233 | 0,715 | 0,936 (libre seul) | libre domine (égalité au faible) |
| x2_s0.8 | LLR du produit | 0,203 / 0,238 / 0,238 | 0,720 | 0,253 | {1,3} au-dessus |
| x3_s0.8 | gaussien | 0,090 / 0,096 / 0,162 | 0,715 | 0,885 | partage au-dessus |
| x3_s0.8 | meilleure borne | 0,090 / 0,096 / 0,177 | 0,720 | 0,895 | partage au-dessus |
| x3_s0.8 | LLR du produit | 0,080 / 0,095 / 0,176 | 0,720 | 0,774 | partage au-dessus |

« Meilleure borne » : le maximum des bornes basses disponibles pour chaque couple (récepteur,
alphabet). Toutes les lignes sont dans `partage.csv`.

Lecture : la piste (3) n'a d'intérêt que pour un récepteur faible dont le détecteur traite chaque
cellule seule. Avec un détecteur par bloc, le binaire libre domine aux deux récepteurs, sauf au plus
faible ; là, la piste (3) passe sous la droite de partage avec les super-blocs. Ces informations
supposent des codes adaptés à chaque récepteur, au sens de la diffusion statique (§ 4.2 de
l'antériorité). Le LDPC à rendement fixe actuel ne les atteint pas : à ÷2 avec flou, l'information
du binaire libre (0,203 à 0,259 bit par cellule) reste sous le rendement 1/3 du code le plus robuste
(`MULTIRECEPTEURS_preuves.md` § 4.2).

## 6. Décisions proposées

| Question | Réponse mesurée | Décision proposée |
|---|---|---|
| La couche de densité {1,3} est-elle lisible par un récepteur faible ? | Oui jusqu'à ÷2 sans flou (0,93 bit par bloc), à moitié à ÷2 avec flou (0,62) | - |
| Donne-t-elle au faible plus que le binaire libre ? | Non avec un détecteur par bloc, sauf au plus faible (+6 %) ; oui avec les LLR par cellule (+6 à +18 %) | Comparer les pistes avec un détecteur conjoint, jamais avec des LLR par cellule seuls |
| Combien coûte-t-elle au fort ? | 17 à 24 % | - |
| Bat-elle le partage de surface avec des super-blocs ? | Non, là où la question se pose (÷3 avec flou) | Ne pas prioriser la piste (3) ; garder les super-blocs (piste 4) comme couche robuste de référence |
| Parité (OnionCode) ? | S'effondre (0,001 bit par bloc au plus faible) | Écartée, comme le recommandait l'antériorité |
| Blocs 4 × 4 {7,9}, seuil 3 × 3 ? | Pas de marge pour une couche robuste (4,6 % et 6,7 % d'erreur au fort) | Écartés comme couche robuste |
| Le calcul idéalisé du § 4.2 est-il utilisable pour présélectionner ? | Oui pour la moyenne de bloc (à 0,05 bit près pour {1,3} et {0,4}) | Le garder, avec le bruit mesuré par poids (modèle (b)) |
| Ce qui manque le plus au récepteur faible | Le voisinage : connaître l'anneau double l'information du compte au plus faible | Mesurer un détecteur conjoint par voisinage (égaliseur à voisinage, puis décodage par blocs) sur les récepteurs émulés avant toute nouvelle modulation |

Ces décisions ne valent que pour la présélection. La validation reste physique (directive, point
G) : séance multi-modes du S24+ (`research/lab/campaigns/seance1/plan.tsv`, étapes A-m1, A-m5, A-m3, A-m6,
A-d1, A-d5, A-d3, A-d6, puis FF1 aux codes 0 et 1 en 1440p, 1080p et 720p). Ce sera un appareil, deux
modes, en séquence. Le présent outil prend en entrée toute rafale FF1 que le récepteur du produit
verrouille ; appliqué aux rafales filmées en 1440p, 1080p et 720p, il remplacerait les lignes REJEU
NON VALIDÉ par des REJEU (NOT RUN : ces captures n'existent pas encore).

## 7. Limites et NOT RUN

- **Voisinage non contraint.** Les blocs retenus ont des voisins binaires i.i.d., pas ceux d'une
  vraie émission de la piste (3) ou de super-blocs. La variante `voisins_dans_W` ne le corrige que
  sur les quatre blocs voisins, et seulement là où l'effectif suffit ({1,3} : environ 1,6 million de
  blocs ; {0,4} : environ 1 500, indicatif).
- **Une seule rafale** (F-r3, 300 images, 200 états), cadrage 0,964, un seul téléphone.
- **Récepteurs faibles émulés** (`vqlab downscale`, courbe sRGB supposée, flou 0 ou 0,8 px) : REJEU
  NON VALIDÉ. Les deux flous encadrent peut-être la réalité ; rien ne le prouve.
- **Estimateurs.** Ce sont des bornes basses (décodeurs désadaptés). Le modèle gaussien par mot est
  appris sur les bits émis (états précédents) : un récepteur réel devrait l'apprendre sur des
  pilotes (HYPOTHÈSE de réalisabilité). Il est moins bon que les LLR pour les super-blocs au
  récepteur fort (0,231 contre 0,249 par cellule), où les queues ne sont pas gaussiennes.
- **Information par histogramme** (256 cases) : biais vers le haut pour les petits effectifs
  (super-blocs à voisins contraints, super-blocs 3 × 3 et 4 × 4) ; plage [−1,5 ; 2,5) coupée pour
  les super-blocs noirs 3 × 3 et 4 × 4 aux récepteurs faibles (§ 2.2). Un poids de probabilité
  < 1 % trop peu représenté dans une clé est retiré et les lois renormalisées (4 × 4 libre).
- **Valeurs souples du produit** (égalisation locale par pilotes, étalonnage `a-hist64x2-w8`) ; ni
  l'égaliseur à voisinage ni l'étalonnage 8 × 5 aveugle ne sont appliqués (NOT RUN). Ils relèvent
  l'information du binaire libre de 0,07 à 0,14 bit par cellule au récepteur fort
  (`FF1_bord_gauche.md` § 10) ; leur effet aux récepteurs émulés n'est pas mesuré.
- **NOT RUN** : aucun décodage LDPC des alphabets étudiés (informations seulement) ; aucune émission
  réelle de la piste (3) ni de super-blocs ; aucun récursif 2 × 2 dans 2 × 2 ; aucun rejeu des
  rafales F-r1, F-r2, F-r4 (bruts sur la machine de calcul, hors de portée de ce lot) ; aucune
  capture directe en 2560 × 1440, 1920 × 1080 ou 1280 × 720.
- `cargo clippy --all-targets` sur le crate signale 7 avertissements dans des fichiers existants
  (`ff1.rs`, `ff1edge.rs`), aucun dans les fichiers de ce lot. Ces fichiers n'ont pas été modifiés.

## 8. Régénérer

```sh
cd /d/dev/VORQALUX/VORQALUX_V3 && source tools/env.sh
cd crates/fast/labreplay && CARGO_TARGET_DIR=D:/dev/VORQALUX/.target/ff1-labreplay \
  cargo build --release --offline -j 6 && cd -
# 7 rejeux (copie de 300 images, 2,5 Gio ; jeux réduits supprimés au fur et à mesure)
RAYON_NUM_THREADS=6 bash research/reports/data/architectures_prelim/prelim.sh D:/dev/VORQALUX/work/q123/prelim
# tables du rapport
python -I -X utf8 research/reports/data/architectures_prelim/analyse.py \
  D:/dev/VORQALUX/work/q123/prelim research/reports/data/architectures_prelim
```

Pièces : `prelim.sh` (rejeux), `analyse.py` (synthèse, modèles (a) et (b), partage),
`resumes_outil.txt` (résumés de l'outil, SHA-256 des binaires), `recepteurs.csv`,
`moyennes_poids.csv`, `hist_2x2.csv`, `marges.csv`, `info_moyenne.csv`, `info_llr.csv`,
`minoritaires.csv`, `modele_ideal.csv`, `partage.csv`. Les sorties brutes par récepteur
(`hist_moyenne.csv` 3 × 3 et 4 × 4, `hist_minoritaires.csv`, `etats.csv`) restent dans le dossier
de travail ; elles se régénèrent par `prelim.sh`.
