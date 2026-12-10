# Séance H, volet B : diagnostics et application des critères du registre (DIAGNOSTIC)

2026-12-10, après la séance. Registre FIGÉ `registre_H.json` (volet_B) appliqué MÉCANIQUEMENT
(`b_criteres.py` → `criteres/criteres.txt`) ; verdict du produit lu dans les rapports du PC (`b_produit.py`).
Commandes figées, une prise à la fois, dans l'ordre filmé, sans modification (`h_volet_B.sh` contrôle les
empreintes avant lancement) : `c_prise.sh` `9a1dc6bd…`, `c_prise_purete.sh` `98dfee28…`, `r_prise.sh`
`60b136b5…` ; fichier émis `f6b642de…`. Écarts : la copie de `r_prise.sh` restée sur la machine de calcul
(`d207aa6a…`) n'était pas la version figée (seule différence : une valeur par défaut de `TRAVAIL`) ; la
version figée du dépôt a été recopiée à côté et c'est elle qui a tourné. Les `tx_log.jsonl` manquaient sur
la machine de calcul : copiés depuis le dossier de séance (empreintes vérifiées des deux côtés).

**Prises retenues : les quatre** (contrôle OK, émission E20261210-130928-H-B20). Échelles médianes éq. 4K :
HB-E5-1 0,474 et HB-E5-2 0,480 (fenêtre [0,44 ; 0,52], et dans [0,47 ; 0,51] : « répétition de la prise
E5 de G ») ; HB-E5p-1 0,942 et HB-E5p-2 0,947 (fenêtre [0,88 ; 1,04]).

## Tableau (blocs `c8:0` perdus ; `c2:2`, `c2:3`, `c4:3` : 100 % perdus partout ; rp = rangées propres)

| Prise | Produit (PC) | « sans » 0,95 | « gardée » | 0,95 (purete) | 0,70 (purete) | Charges fausses à 0,70 |
|---|---|---|---|---|---|---|
| HB-E5-1 | INCOMPLETE, 535/1089, rp 0,467 | INCOMPLETE, 535, rp 0,467 | PASS, 128, rp 0,635 | INCOMPLETE, 535 | PASS, 0, rp 0,942 | 0 |
| HB-E5-2 | INCOMPLETE, 447/1086, rp 0,418 | INCOMPLETE, 447, rp 0,418 | PASS, 81, rp 0,553 | INCOMPLETE, 447 | PASS, 0, rp 0,834 | 0 |
| HB-E5p-1 | PASS 53,1 s, 212/1086, rp 0,636 | PASS, 212, rp 0,636 | PASS, 77, rp 0,724 | PASS, 212 | PASS, 0, rp 0,888 | 0 |
| HB-E5p-2 | PASS 45,2 s, 95/1086, rp 0,652 | PASS, 95, rp 0,652 | PASS, 57, rp 0,699 | PASS, 95 | PASS, 0, rp 0,822 | 0 |

CRC faux 0 partout ; fichier au SHA-256 attendu pour chaque PASS. Rejeux ff1-run à 0,70 (`ff1.csv`) :
code 0, 0 charge fausse, 0 bloc en désaccord (réel et coset), 0 état incohérent, `fast-decode` identique
sur 1 160, 1 160, 1 159 et 1 159 états. La chaîne de diagnostic « sans » redonne exactement le produit du
PC (mêmes pertes, mêmes rangées propres). Formes amplitude, image et pur : `criteres/tableau.csv`. Aucun
état en baisse à 0,70 contre 0,95 ; « gardée » : 1 ou 2 états `c8:0` (3 à 6 blocs) sur trois prises.

## Critères appliqués (mots du registre)

- QB1 (rapporté à part, produit) : « la double distance échoue encore à M = 20 avec le décodeur du
  produit » (HB-E5-1 et HB-E5-2 INCOMPLETE).
- QB2 : « répliqué sur 2 prises » (« sans » INCOMPLETE et « gardée » PASS dans HB-E5-1 et HB-E5-2).
- QB2b : « répliqué sur 2 prises », réplications recevables (charges_fausses 0, blocs_reel_desaccord 0,
  crc_faux 0). c8:0 perdus 535 → 0 et 447 → 0 ; rangées propres 0,467 → 0,942 et 0,418 → 0,834 ; ff1-run
  code 0, coset 0, incohérents 0. Aucune prise « sans objet », « non recevable » ni « non jugeable ».
  QB2 et QB2b sont jugées séparément, sans classement.
- QB4 : « non répété » : écarts de rangées propres « sans » GC-E5p - GC-E5 de 0,170 (HB-E5-1 avec HB-E5p-1)
  et 0,234 (HB-E5-2 avec HB-E5p-2) ; le seuil de 0,20 n'est atteint que dans la seconde paire.
- QB3 : sans objet (émission M = 32 omise par la règle de temps).

## Prédictions

- Tenues : P-B1 (c8:0 perdus au produit 49,1 % et 41,2 %, INCOMPLETE) ; P-B2 (« gardée » PASS, c8:0
  11,8 % et 7,5 %) ; P-B2b (0 c8:0 perdu, PASS, 0 charge fausse, 0 CRC faux) ; P-B4b (0 et 0).
- P-B3 DÉMENTIE : PASS dans les deux prises et c8:0 refusé par (c) dans les deux (bornes 0,175 et 0,089,
  recalculées ici), mais rangées propres « sans » de 0,636 sur HB-E5p-1, hors de [0,65 ; 0,85].
- P-B4 DÉMENTIE (« gardée » : 77 et 57 blocs c8:0 perdus, pas 0). P-B7 DÉMENTIE (0,170 et 0,234).
- P-B8 DÉMENTIE : rangées plus proches de c ± 1 que de c de 0,129 % (HB-E5-1, 0,95) à 1,488 %
  (HB-E5-1, 0,70) sur les prises E5, et 0,158 % sur HB-E5p-2 à 0,70. En information : elles sont toutes
  dans les types illisibles (erreur dure 0,27 à 0,42) ; sur `c8:0`, 0 à chaque seuil et dans chaque prise.
- P-B5, P-B6 : non jugeables (émission M = 32 omise).

## Point 4 : états « incohérents » (DIAGNOSTIC, hors critère ; `point4/`, `compact/incoherents_*`)

- Ma chaîne rend le même verdict que le PC à 0,95 (`r_prise`, seuil ref) : code 6, listes d'états
  identiques (14 sur HB-E5-1, 14 sur HB-E5-2, 1 sur HB-E5p-2, 0 sur HB-E5p-1). À 0,80 et à 0,70 : 0 état
  incohérent dans les quatre prises.
- Ce que sont ces états : chacun n'est vu que par 1 ou 2 observations ayant 0,25 à 2,75 % de rangées
  propres (1 400 à 15 400 cellules), sans pilote lu sauf un état. Tous sont de types illisibles (`c4:3`
  17, `c2:3` 7, `c2:2` 5 ; erreur dure médiane des états cohérents de ces types 0,27 à 0,42) ; aucun
  `c8:0`. La règle du rejeu (au moins 1 000 cellules, erreur > 0,30, aucun pilote lu ou erreur > pilotes
  + 0,20) les classe incohérents. Compteurs croissants avec les images, répartis sur toute la prise
  (images 91 à 1 730 ; 100 à 1 716) : ni journal tronqué, ni mélange d'émissions. HYPOTHÈSE la plus
  simple : un artefact de la règle sur des observations minuscules de types illisibles, pas un défaut de
  régénération. Même phénomène dans G : GC-E5 a 14 états du même profil (`c4:3` 9, `c2:3` 4, `c2:2` 1 ;
  au plus 3 % de rangées propres), et 0 à 0,70 ou avec « gardée ».
- Admission type par type : le code 6 est admis par le point 1. Aucun état `c8:0` n'est incohérent, donc
  la GMI de `c8:0` n'est pas touchée ; les clauses (b) et (c) lisent `types.csv` du verdict, où ces états
  comptent. Charges fausses de QB2b : lues à 0,70, sans état incohérent ; à 0,95, les états incohérents
  n'ont aucun bloc décodé ni CRC faux. Rien n'est caché.

## Limites et NOT RUN

- Une prise par condition, téléphone tenu à la main ; DIAGNOSTIC sur la machine de calcul, pas le produit ;
  une exécution par commande (décodage déterministe) ; dans les copies de `summary.txt`, les tirets longs de l'outil sont remplacés par « - ». Admission par `admission_par_type.py` : NOT RUN
  ici (PC) ; la borne (c) de P-B3 est recalculée sur `types.csv` du verdict. NOT RUN : QB3, P-B5, P-B6
  (M = 32 omise) ; répétitions. Calcul : 136,5 min sur 150.
