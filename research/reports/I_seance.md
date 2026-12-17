# Séance I : seuil de pureté 0,70 contre 0,95 en temps réel sur le téléphone (2026-12-11)

Registre figé et publié avant tout essai compté (`data/i_seance/registre_I.json`, SHA-256
`b8fd4e05…9bf16`, commit public `ff2b04d`). Mode d'emploi : `I_seance_mode_emploi.md`. Pièces :
`data/i_seance/seance_20261211/` (dépouillement, essais par bloc, empreintes des binaires). Les traces
et bilans de chaque essai restent hors dépôt. Étiquettes : MESURE, CALCUL, HYPOTHÈSE, NOT RUN.

## 1. Conditions (MESURE)

- Émission continue du programme `c2:3x4,c2:2x3,c4:3x4,c8:0x5`, tenue 6, fichier de 512 Kio, sur la
  dalle du portable (3200 × 2000, 120 Hz), binaire de la révision `85cccc4` : 20 033 états en
  1 002 s, 0,21 % d'états prolongés, 50 rafraîchissements manqués estimés, aucun état présenté faute
  d'être prêt.
- Réception : S24PLUS-A tenu à la main, caméra 0, décodage en temps réel sur le téléphone,
  application de test reconstruite ce jour (ABI 2.3), égaliseur coupé, saut adaptatif et dégradation
  par défaut du produit. Variante D : aucun réglage (pureté effective 0,95) ; variante P :
  `ruler_purity` 0,70. La pureté effective est lue dans la trace native de chaque essai : conforme
  dans les 13 essais (mise en route comprise).
- 12 essais comptés, tous valides (aucun nul) ; état thermique 0 du début à la fin ; batterie 33,7 à
  37,0 °C.

## 2. Résultats (MESURE ; temps depuis l'origine de l'essai jusqu'au fichier vérifié)

| Bloc | Variante | Essais valides | Fichier reconstruit | Temps jusqu'au fichier (s) | Médiane (s) |
|---|---|---|---|---|---|
| 1 : environ 64 cm, 1280 × 720 | D (0,95) | 4 | 4 | 43,6 ; 59,6 ; 72,1 ; 75,2 | 65,8 |
| 1 : environ 64 cm, 1280 × 720 | P (0,70) | 4 | 4 | 41,3 ; 41,3 ; 41,4 ; 41,5 | 41,4 |
| 2 : environ 32 cm, 1920 × 1080 | D (0,95) | 2 | 2 | 4,6 ; 4,8 | 4,7 |
| 2 : environ 32 cm, 1920 × 1080 | P (0,70) | 2 | 2 | 4,6 ; 4,7 | 4,7 |

- Bloc 1 : avec 0,70, le type `c8:0` décode 774 à 778 blocs sur 774 à 783 montrés (5 perdus au plus)
  et le fichier arrive en 41,3 à 41,5 s à chaque essai ; avec 0,95, il en faut 837 à 1 419 montrés
  pour 779 à 798 décodés, et le fichier arrive en 43,6 à 75,2 s. Les types `c2:2`, `c2:3` et `c4:3` ne
  décodent rien à cette distance, dans les deux variantes, et sont sautés par la politique
  (`type_skipped` 656 à 800 pour P, 835 à 1 620 pour D, compté par image).
- Bloc 2 : mêmes temps pour les deux variantes ; `c4:3` et `c8:0` décodent tout, `c2:2` et `c2:3` rien.
- 0 bloc à CRC faux, 0 fichier faux, SHA-256 du fichier identique dans les 12 essais ; 0 à 2 états
  abandonnés par essai.

## 3. Verdict selon le registre

**FAVORABLE** : réussites égales (4 sur 4) et temps médian de P réduit de 37 % au bloc 1 (règle : au
moins 15 %) ; garde-fous G1 (aucun fichier faux), G2 (aucun CRC faux) et G3 (bloc 2 : P aussi souvent
et pas plus lent) tenus. Portée : ce téléphone, ce signal, ces deux distances, quatre essais par
variante ; pas de statistique fine.

Prédictions (HYPOTHÈSE avant la séance) : PI-1 (P reconstruit au moins 3 fois sur 4) tenue ; PI-2
(D reconstruit au plus 1 fois sur 4) NON tenue : D a reconstruit 4 fois sur 4, en 59,6 s ou plus dans
3 essais ; hors ligne, les prises de 60 s environ restaient incomplètes à 0,95 et la limite de 90 s
de la séance lui a laissé le temps de finir ; PI-3 (médiane de P entre 30 et 60 s), PI-4 (ni fichier
faux ni CRC faux), PI-5 (types hors de portée sautés) et PI-6 (bloc 2 tout reconstruit) tenues ;
PI-7 (P décode des blocs `c2:3` au bloc 2) NON tenue : sans égaliseur, ni `c2:2` ni `c2:3` ne
décodent à 1920 × 1080, dans aucune variante ; l'interaction entre pureté et saut sur `c2:3` n'a donc
pas pu être observée en temps réel.

## 4. Ce qui reste avant de changer le défaut

Décision du propriétaire. Restent : charges fausses à 0,70 (CRC juste, contenu faux), non comptées
par cette séance au-delà du SHA-256 du fichier ; prises F-r1, F-r2, F-r4 hors ligne ; un essai avec
égaliseur ou à une distance où `c2:2` et `c2:3` décodent, pour l'interaction avec le saut ; d'autres
téléphones et écrans.

## 5. Plein écran FF1 après MIG-8c

L'émission de la séance, faite avec le runtime d'émission descendu dans `vorqalux-tx`, tient 0,21 %
d'états prolongés sur 16,7 minutes (critère : 2 % au plus ; séance H, binaire d'avant : 0,31 à
0,99 %). Les essais de 30 s de l'après-midi (1,11 % contre 0,61 à 0,64 %) avaient été faits sur une
machine à court de mémoire. Pas de régression.
