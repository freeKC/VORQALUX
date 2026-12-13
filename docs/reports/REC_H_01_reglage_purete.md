# REC-H-01 : seuil de pureté réglable, saut adaptatif et interaction entre types (2026-12-11)

Mesures hors ligne faites le 2026-12-11 avec `fast-decode --neighbor-eq` du binaire de la révision
`3fb6051` (décodeur de cœur non modifié), sur les prises conservées en local des séances B, G et H.
Étiquettes : MESURE (décodage fait ce jour), TEST (prédiction vérifiée état par état), CALCUL,
HYPOTHÈSE, NOT RUN. Machine chargée : les durées murales des tableaux sont indicatives, les comptes
sont exacts. Décisions du propriétaire du même jour : seuil par défaut 0,95 conservé jusqu'à la
validation complète de 0,70 ; pas de plafond d'itérations pour le moment.

## 1. Le réglage du produit reproduit les diagnostics (MESURE)

Le champ `ruler_purity` de la session (défaut 0,95, bornes 0,50 à 1,00) et l'option `--ruler-purity`
de la CLI de recherche donnent, à 0,95 comme à 0,70, les chiffres archivés des diagnostics des
séances G et H : 404 comparaisons, 0 écart (types, codes, prises, gel 0,70 de H). Seule exception
connue, GA-E3 : 1 bloc `c2:3` de plus aux deux seuils, écart déjà documenté entre constructions
(`data/g_etude_purete_20261207/sorties/controle_GA-E3.txt`).

## 2. 0,95 contre 0,70 sur 13 prises (MESURE, saut coupé ; `data/rec_h_01_20261211/prises_095_070.csv`)

- Aucune prise ni aucun type où 0,70 décode moins de blocs que 0,95.
- Trois verdicts passent d'INCOMPLETE à PASS : GC-E5, HB-E5-1, HB-E5-2 ; aucun dans l'autre sens.
- 0 CRC faux ; fichier au SHA-256 attendu à chaque PASS.
- Gains : GC-E3 13 481 vers 14 893 blocs (`c2:3` 12 vers 788) ; GA-E3 `c2:3` 5 128 vers 14 564 ;
  `c8:0` complet (1 086 ou 1 089 blocs) sur les six prises lointaines.
- Prises proches (GC-E1, GC-E2, GC-E4, GA-E1, F-r3) : identiques aux deux seuils.
- NOT RUN : charges fausses à 0,70 (aucun `ff1-run` local ne lit le seuil ; les archives du
  diagnostic donnaient 0) ; F-r1, F-r2, F-r4 (images brutes absentes en local) ; temps réel sur le
  téléphone.

## 3. Saut adaptatif existant (MESURE ; `saut_par_type.csv`, `purete_saut_matrice.csv`)

La politique de saut des types hors de portée (active dans le produit en temps réel, coupée hors
ligne par défaut) a été mesurée hors ligne par `--skip-policy on`, sur 7 prises aux deux seuils
(28 cases) :

- aucun verdict ni fichier changé ; itérations LDPC divisées par 6,3 à 7,7 sur les prises
  lointaines (GC-E5p à 0,95 : 1 717 075 vers 226 325, aucun bloc perdu) ;
- GC-E3 à 0,95 : itérations divisées par 2,5 ; 12 blocs `c2:3` perdus, 42 blocs `c2:2` gagnés ;
- GC-E3 à 0,70 : `c2:3` décode par bouffées et perd 95 blocs sur 788 (89 dans 7 états sautés qui
  décodaient) pour 25 gagnés sur `c2:2` : net 70 blocs en moins sur 14 893, soit 5 % du gain de
  0,70 ; les itérations ne sont plus divisées que par 1,3.

Plafond d'itérations (CALCUL exact sur le relevé par bloc `--blocks-csv`, saut coupé ;
`plafonds_calcules.csv`, `iterations_blocs_decodes.csv`) : un plafond global perd 2 251 à 6 709
blocs `c2:2` de GC-E3 selon sa valeur (ses blocs convergent en 17 itérations en médiane, 42 au
neuvième décile) ; un plafond à 10 réservé aux types en échec depuis 8 états ne perd aucun bloc
sur GC-E5p et les 12 blocs `c2:3` de GC-E3. Non retenu pour le moment (décision du propriétaire).

## 4. Interaction entre types lors du saut (TEST)

En session à types mêlés, le récepteur tient un décodeur par taille de cellule, commun aux codes de
cette cellule (`crates/fast/src/ff1/receiver.rs`, `cell_decoder_for`), avec deux fenêtres causales
de 8 états : égaliseur à voisinage et étalonnage par pilotes. Un état sauté n'est pas préparé et
n'entre dans aucune des deux fenêtres ; les états suivants de la même cellule sont donc égalisés et
étalonnés sur une autre histoire. Vérifié état par état sur GC-E3 : à histoire identique, état
identique (6 sur 6 à 0,95 ; 139 `c2:2` et 186 `c2:3` à 0,70) ; tous les états qui changent ont une
histoire différente. Les types seuls dans leur cellule (`c4:3`, `c8:0`) ne changent sur aucune des
7 prises.

Sens de l'effet : sur GC-E3, retirer `c2:3` de la cellule profite à `c2:2` dans les quatre
comparaisons (+18 à +49 blocs sur environ 8 300 à 9 000), avec un brassage par état bien plus grand
que le solde. Une seule prise informative : effet systématique non établi (HYPOTHÈSE). NOT RUN :
canal de l'étalonnage seul (égaliseur coupé, réglage par défaut du produit : `c2:2` ne décode rien
sans égaliseur sur GC-E3) ; GA-E3 avec le saut ; canaux propres au temps réel (recalage amorti,
choix de l'ancre, dégradation graduée).

## 5. Charges fausses à 0,70 (MESURE du 2026-12-11 au soir ; `charges_fausses_070.csv`)

Rejeu par `ff1-run` de `ff1-labreplay`, qui compare chaque charge décodée à la charge émise (fichier
et journal d'émission), avec l'option de recherche `--ruler-purity` ajoutée ce jour (front du
récepteur du produit ; sans l'option, sorties identiques à l'octet : relevé F-r3 sans écart).

- **0 charge fausse à 0,70 sur 115 043 blocs au CRC juste** (13 rejeux, 10 prises des séances B, G
  et H : GC-E1, GC-E3, GC-E5, GC-E5p, GA-E3, HB-E5-1, HB-E5-2, HB-E5p-1, HB-E5p-2, F-r3 ; dont 3 sans
  égaliseur, réglage du produit) ; à 0,95 : 0 sur 121 517 (6 rejeux).
- États : 0 état incohérent, 0 état de type faux, 0 observation plus proche d'un état voisin à 0,70,
  sur 13 689 états et 20 239 observations ; les 19 rejeux concordent état par état avec le rapport
  `fast-decode` du même seuil.
- Point à suivre (DIAGNOSTIC) : à 0,70, 14 petites observations du type `c8:0` sont classées
  « identité douteuse » sur les prises lointaines (GC-E5 4, GC-E5p 1, HB-E5p-1 1, HB-E5p-2 8, contre
  1 à 0,95 sur cette dernière) : 0,5 à 8,5 % de rangées propres, erreur dure de 0,32 à 0,46 ; leurs
  états ont tous décodé leurs 3 blocs, justes. HYPOTHÈSE non vérifiée : des rangées d'un autre état
  admises à 0,70 ; le code correcteur et le CRC les ont absorbées dans tous les cas observés.
- Écart aux archives : GC-E3, seuls les champs du rejeu « en coset » diffèrent de l'étude G (code 4
  devenu 0) ; cause non établie ; charges fausses, rejeu réel et étalonnage identiques.
- NOT RUN : six rejeux à 0,95 avec égaliseur (couverts par les archives G et H), la plupart des prises
  sans égaliseur, GC-E2, GC-E4, GA-E1, F-r1, F-r2, F-r4, le saut actif (non réglable dans `ff1-run`),
  le comptage par rangée.

## 6. Reste à faire pour valider 0,70

Faits depuis : charges fausses à 0,70 (§ 5) ; temps réel sur le téléphone (séance I,
`I_seance.md` : verdict favorable). Restent : prises F-r1, F-r2, F-r4 (images brutes absentes en
local) ; vidage par rangée des observations « identité douteuse » ; un essai où `c2:2` et `c2:3`
décodent en temps réel, pour l'interaction avec le saut. Le changement du défaut est une décision
du propriétaire.

## 7. Décision du 2026-12-12

Le propriétaire a délégué l'arbitrage du seuil. Décision prise par délégation, révisable par lui :
**le défaut du récepteur FF1 passe de 0,95 à 0,70 ; 0,95 reste réglable** (champ JSON
`ruler_purity` de la session native, options `--ruler-purity` de `fast-decode` et de `ff1-run`).
Motifs : aucune prise ni aucun type où 0,70 fait moins bien (§ 2), 0 charge fausse sur 115 043
blocs (§ 5), temps réel favorable sur le téléphone (séance I). Mise en œuvre : constante
`FF1_RULER_PURITY` de `vq-fast`, défaut de `Ff1ReceiverConfig` (hors ligne, temps réel, session
native, outils), ABI 2.4. Réserves gardées : temps réel mesuré sur un seul téléphone et un seul
écran ; prises F-r1, F-r2, F-r4 non rejouées ; observations `c8:0` d'identité douteuse à suivre
(§ 5) ; front du labo (`FrontEnd`) inchangé à 0,95, non évalué.
