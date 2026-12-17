# Profilage du pipeline actuel avant toute accélération matérielle (2026-12-10)

Directive du 2026-12-10 : profiler avant d'accélérer. Aucun code de production modifié ; crates
mesurées au commit `86bad4b`. Pièces : `research/reports/data/accel_20261210/` (`SHA256SUMS.txt`).
Étiquettes : **MESURE** (instrument exécuté), **CALCUL**, **HYPOTHÈSE**, **NOT RUN** ; téléphone :
profil MESURÉ le 2026-12-10 à froid (§ 6), le reste REPRIS de rapports antérieurs.

## 0. Résumé

- **Le LDPC ne domine pas en réception nominale** (4K FF1, réglage temps réel) : 21 % du calcul
  sur PC, 12 à 22 % sur le S24+. Le « front optique » (échantillonnage, recalage, égalisation,
  règles) pèse **56 à 60 %** sur PC, 58 à 66 % sur le S24+ à froid : premier candidat (×2,3 à ×2,9).
- **Le LDPC domine quand le récepteur ne peut pas décoder** (FF1-H filmée en 1080p ou 360p) : 60 à
  71 % hors ligne, blocs non convergents (MESURE). Remède d'abord algorithmique (plafond, saut).
- **Sur ce PC, le calcul ne limite pas le temps réel 4K** : ×1 et ×1,5 tenus 3 fois sur 3, 1,6 à
  1,8 cœur à ×1 ; en 1080p et 360p FF1-H, non tenu par des états **jamais vus** (optique).
- **Sur le téléphone, le calcul limite** : bridé, le front double (67 ms par image), 4 fronts pour
  4K à 30 i/s ; 5,0 à 5,6 cœurs à trois capteurs 1080p (repris). À froid le 2026-12-10 : mêmes
  coûts qu'au 2026-12-05 à 1 % près : la migration et les lots multi-sources n'ont rien changé.
- **Ne pas accélérer** : copie (1,3 à 1,7 % sur PC), files, bandeaux, π⁻¹, marqueurs en suivi,
  ingestion RaptorQ (13 % d'un fil au besoin), rendu de l'émission, capture (0,42 cœur).

## 1. Protocole (MESURE)

PC : i9-13980HX (8 cœurs P, 16 E), Windows 11, binaires release x86-64 de base (SSE2). Session
**déverrouillée** à chaque passe (`journal.txt`), charge d'autres processus 6 à 31 % ; processus
restreint aux cœurs P (masque `5555`, `scripts/run_p.sh`) ; trois passes, dispersion = min et max.
Jeux réels : extrait F-r3 du banc du téléphone (26 images 4K, FF1 code 3), F-r3 200 à 440 ; séance G,
émission FF1-H à quatre types : GC-E1 (3840 × 2160), GC-E3 (1920 × 1080), GC-E5p (640 × 360).
Charge ramenée à 30 images/s et 20 états/s (CALCUL sur les moyennes mesurées, comme le banc).

## 2. Réception : coût par étage, un fil (`vq_fast_bench stages`)

Part du calcul et gain maximal si l'étage seul devenait gratuit (Amdahl, 1 / (1 - p)), réglage
`suivi_n2` du temps réel. S24+ : grand cœur c3 à froid, même réglage, extrait F-r3, profil du
2026-12-10 (§ 6, `telephone_parts.csv`, avec le 2026-12-05 pour comparaison).

| Étage | F-r3 4K FF1 | GC-E1 4K FF1-H | GC-E3 1080p | GC-E5p 360p | S24+ c3 | Accélération envisageable |
|---|---|---|---|---|---|---|
| échantillonnage optique | 24,4 % ×1,32 | 18,9 % ×1,23 | 10,0 % | 7,5 % | 24,3 % ×1,32 | GPU (calcul par pixel), SIMD |
| LDPC | 21,0 % ×1,27 | 20,3 % ×1,26 | 59,9 % ×2,49 | 70,8 % ×3,42 | 19,0 % ×1,23 | SIMD (AVX2), lots GPU |
| recalage | 15,9 % ×1,19 | 24,7 % ×1,33 | 13,4 % | 10,2 % | 18,3 % ×1,22 | GPU, SIMD |
| égalisation du front | 9,7 % ×1,11 | 6,8 % | 3,8 % | 2,9 % | 11,7 % ×1,13 | GPU, SIMD |
| étalonnage et LLR | 9,4 % ×1,10 | 7,7 % | 3,6 % | 3,6 % | 7,6 % | SIMD |
| assemblage et divers | 8,1 % | 6,3 % | 2,8 % | 2,6 % | 8,3 % | aucune (mémoire) |
| règles | 6,1 % | 8,8 % | 4,1 % | 1,3 % | 6,1 % | GPU avec le front |
| marqueurs (suivi) | 4,0 % | 5,3 % | 1,9 % | 0,5 % | 2,9 % | aucune |
| π⁻¹ et débrouillage | 1,4 % | 1,0 % | 0,4 % | 0,5 % | 1,7 % | aucune |
| bandeaux | 0,1 % | 0,2 % | 0,1 % | 0,1 % | 0,2 % | aucune |
| **total (ms de calcul par s)** | 1 534 (1 475 à 1 568) | 1 089 | 2 581 | 2 308 | 1 401 | |

Dispersion des parts entre passes ≤ 0,7 point (`stages_parts.csv`). Front optique (CALCUL) : 56,1 %
(F-r3), 59,2 % (GC-E1), 60,4 % (S24+ c3), soit ×2,28, ×2,45, ×2,52 au plus, ×1,73 à ×1,83 à facteur
4 ; étages par état (étalonnage, π⁻¹, LDPC) : 31,7 % (F-r3, ×1,46), 74,8 % (GC-E5p, ×3,97).

- Marqueurs : détection complète 18,3 ms par image (24 % en `complet`), 1,4 à 2,0 ms en suivi.
  Égaliseur à voisinage : 3,5 %, mais LDPC 21,0 → 13,9 % ; total F-r3 1 534 → 1 466 ms/s.
- Même extrait : 1 456 ms/s sur ce PC contre 1 401 sur le grand cœur du S24+ ; LDPC 15,7 contre
  13,3 ms par état. HYPOTHÈSE : décodeur entier vectorisé en SSE2 seulement sur x86-64 (NEON sur arm64).
- GC-E3, GC-E5p : 1 775 et 360 blocs décodés sur 12 175, 18,8 à 22,1 itérations par bloc (MESURE).

## 3. Temps réel à plusieurs fils (`vq_fast_bench realtime`, 20 s, 3 passes)

`Ff1Realtime` (fronts, 1 étalonnage, 2 LDPC), jeu rejoué en boucle à la cadence du capteur ; ms.

| Réglage | Tenu | Copie p50 | Front p50 / p95 | Étal. p50 | Attente étal. p95 | LDPC p50 | État p50 / p95 | Cœurs occupés |
|---|---|---|---|---|---|---|---|---|
| F-r3 ×1, 2 fronts | 3/3 | 0,89 à 0,96 | 32,6 à 34,0 / 64 à 71 | 14,2 à 15,0 | 2,0 à 3,3 | 18,2 à 19,7 | 62 à 64 / 80 à 97 | 1,73 à 1,83 |
| F-r3 ×1, 3 fronts | 3/3 | 0,74 à 0,83 | 30,7 à 32,5 / 59 à 64 | 13,1 à 14,2 | 0,6 à 2,0 | 17,0 à 18,3 | 57 à 61 / 71 à 83 | 1,62 à 1,74 |
| idem + égaliseur | 3/3 | 0,84 à 1,08 | 30,8 à 33,8 / 60 à 76 | 16,2 à 18,1 | 3,3 à 15,1 | 10,3 à 11,8 | 54 à 61 / 70 à 104 | 1,56 à 1,80 |
| F-r3 ×1,5, 3 fronts | 3/3 | 0,92 à 1,08 | 32,5 à 37,5 / 65 à 85 | 14,2 à 16,6 | 14,7 à 20,2 | 19,7 à 22,7 | 71 à 89 / 94 à 152 | 2,67 à 3,13 |
| GC-E1 4K ×1, 3 fronts | 3/3 | 0,78 à 0,87 | 17,5 à 18,1 / 61 à 63 | 4,1 à 4,3 | 11,8 à 12,6 | 1,6 à 1,8 | 51 à 53 / 89 à 90 | 1,14 à 1,18 |
| GC-E3 1080p ×1 | 0/3 | 0,22 à 0,26 | 12,4 à 13,9 / 61 à 67 | 4,2 à 4,3 | 5,3 à 15,1 | 1,7 (p95 211 à 230) | 87 à 121 / 286 à 344 | 1,66 à 1,86 |
| GC-E5p 360p ×1 | 0/3 | 0,03 à 0,04 | 2,6 à 2,7 / 56 à 61 | 3,6 à 3,7 | 13,3 à 14,8 | 45 à 47 (p95 227 à 250) | 163 à 170 / 307 à 359 | 1,58 à 1,61 |

- Copie 4K : 22 à 32 ms par seconde, **1,3 à 1,7 %** du calcul (CALCUL) ; attentes d'entrée et
  LDPC p95 ≤ 2,2 ms en 4K.
- GC-E3, GC-E5p : 66 à 112 états perdus par passe **jamais vus** (aucune image retirée), 0 à 8
  abandonnés avant LDPC, 9 à 47 au LDPC plafonné (20), fils LDPC à 0,96 à 1,14 cœur sur 2, attente
  LDPC p95 121 à 167 ms (MESURE) : limite surtout optique (HYPOTHÈSE), puis LDPC non convergent.

## 4. LDPC seul, transport, multi-sources

- LDPC entier synthétique, un fil (`ldpc.txt`) : code 3 au seuil 10,2 à 10,7 Mbit/s, à +1 dB
  40,1 à 46,4 (MESURE) ; S24+ c3 : 17,3 et 43,5 le 2026-12-05 (repris), voir § 6.
- Ingestion `vq-rx` (RaptorQ, Merkle, écriture) : 52 222 à 54 554 symboles/s sur un fil ; besoin
  7 060 à 20 états/s : 13 % d'un fil (CALCUL).
- Multi-sources (`vq_ffi_multi_replay`, REJEU sans cadence, GC-E4 et GC-E5, 720p, 600 images) :
  8,4 à 10,3 s par source seule, 12,2 à 12,5 s ensemble, aucun état commun (prises successives).
  Collecteur (`FastSession::fusion_timing`, appel `MultiCollector::ingest_state`, ingestion
  `vq-rx` comprise : majorant du coût propre de la fusion), 2026-12-11, mêmes jeux 720p,
  3 passes, session déverrouillée mais charge de fond de 15 à 36 % (MESURE) : 29 à 51 µs par
  état en moyenne, maximum 0,7 à 7,3 ms ; cumul 13 à 15 ms à 1 source (297 états), 21 à 23 ms
  à 2 (521), 23 à 36 ms à 3 (808 ; 3ᵉ source : GC-E4 images 600 à 1 200). 0,1 à 0,2 % du
  rejeu, 0,3 % d'un cœur au plus à 3 × 20 états/s (CALCUL) : **la fusion n'est pas un
  goulot.** Journaux : `data/accel_20261211/collecteur.txt`. Sur le téléphone : NOT RUN.
- Téléphone, multicapteur : 2,4 cœurs à un capteur, 4,0 à deux, 5,0 à 5,6 à trois en 1080p, temps
  réel jamais tenu (repris, `MC_premieres_mesures.md`, 2026-12-09) ; capture seule le 2026-12-10
  (MESURE, hors dépôt) : 4K + ultra grand-angle 1080p à 29,97 i/s chacun pendant 30 min, 0 image
  perdue, 0,42 cœur pour l'application : la capture n'est pas le goulot.

## 5. Émission (`ff1_bench render`, hors écran, aucune fenêtre)

Préparation d'un état FF1 (codage, entrelacement, peinture), 3840 × 2160, codes 0 à 2, 3 passes
(`render_resume.csv`) : 9,9 à 13,8 ms p50 sur un fil, 2,6 à 3,9 ms sur 8 (MESURE) ; 0,20 à 0,28
cœur à 20 états/s (CALCUL) : pas un goulot. Code 3, envoi au GPU, présentation : NOT RUN ici.

## 6. Téléphone (S24+) : profil du 2026-12-10, comparé au 2026-12-05

Banc `research/tools/ff1_bench_phone.sh prepare --neighbor-eq` puis `run --neighbor-eq` (commit `5af7e0a`,
sources `23407671f651c453`), extrait F-r3 (26 images 4K, FF1 code 3), un fil épinglé par classe, à
froid (thermique 0, branché en USB), 2 répétitions, une passe par classe (MESURE,
`telephone_20261210/`). Décodage identique au PC partout ; avec égaliseur, identité au bit.

| Classe, `suivi_n2` | Total ms/s, 5 → 10 déc. | Front optique | LDPC | Avec égaliseur : front optique ; LDPC ; égaliseur |
|---|---|---|---|---|
| c0 (petits cœurs) | 13 871 → 13 937 (+0,5 %) | 65,5 % ×2,90 | 12,3 % | 66,3 % ; 8,0 % ; 3,1 % |
| c1 | 2 419 → 2 434 (+0,6 %) | 58,6 % ×2,41 | 21,4 % ×1,27 | 61,2 % ; 14,2 % ; 3,7 % |
| c2 | 2 165 → 2 168 (+0,1 %) | 58,6 % ×2,41 | 21,6 % ×1,28 | 61,2 % ; 14,3 % ; 3,7 % |
| c3 (grand cœur) | 1 390 → 1 401 (+0,8 %) | 60,4 % ×2,52 | 19,0 % ×1,23 | 62,4 % ; 12,4 % ; 4,0 % |

- **Les lots multi-sources et la migration (MIG-1 à MIG-4) n'ont rien changé de mesurable** :
  total +0,1 à +0,8 % par classe, parts à 0,5 point près (π⁻¹ de c1 et c2 : -0,7 point), même
  empreinte de décodage (`5062269c…`) ; écart du même ordre que la dispersion entre passes du PC.
- Temps réel ×1 (une passe de 15 s par réglage) : tenu dans les 5 réglages ; 2 fronts : front p50
  32,6 / p95 61,6 ms (32,6 / 64,7 le 5), LDPC p50 31,9 (31,3), copie 3,3 (3,2), 2,06 fils occupés
  (2,06) ; avec égaliseur, 3 et 4 fronts : étalonnage p50 22,0 à 22,5 ms, état p95 134 à 140 ms,
  2,16 à 2,19 fils. Copie : 4,2 à 4,8 % du calcul occupé (CALCUL).
- Bancs synthétiques : LDPC c3 code 3 à +1 dB 27,6 à 37,3 Mbit/s selon la passe (43,5 à 44,5 le
  5), ingestion c3 68 572 symboles/s (126 586) ; sur images réelles le LDPC est inchangé (13,3
  contre 13,2 ms par état). HYPOTHÈSE : fréquence variable pendant ces étapes courtes ; à refaire.
- **Ce que cette mesure ne couvre pas** : à froid seulement (bridé, le front double : 67 ms p50,
  4 fronts, marge 1,25 à 1,5, repris de `FF1_L8_banc_S24.md`) ; FF1 code 3 en 4K seulement (ni
  FF1-H, ni 1080p, ni 360p) ; un seul flux, pas de multicapteur ; caméra arrêtée. NOT RUN :
  profils FF1-H et bridé sur l'appareil, chronométrage de la fusion sur l'appareil (fait sur PC
  le 2026-12-11, § 4).

## 7. Conclusion : candidats classés (CALCUL sur les parts mesurées)

1. **Front optique** (échantillonnage, recalage, égalisation, règles) : 56 à 60 % sur PC, 58 à 66 %
   sur le S24+ (62 % avec égaliseur sur c3) ; gain maximal ×2,3 à ×2,9, ×1,8 à facteur 4. Seul
   levier qui libère des fronts sur le téléphone bridé et multicapteur : GPU (compute shaders), SIMD.
2. **LDPC** : 12 à 22 % en nominal (×1,14 à ×1,28) ; SIMD AVX2 sur PC d'abord (un fil du PC sous
   le grand cœur du S24+). Réception dégradée (60 à 71 %) : plafond et saut des types d'abord.
3. **Étalonnage et LLR, égaliseur** : 7 à 13 % ensemble ; SIMD seulement.
4. **Pas des goulots** : copie (1,3 à 1,7 % PC, 4,2 à 4,8 % S24+), files, bandeaux, π⁻¹, marqueurs
   en suivi, assemblage (mémoire), ingestion RaptorQ, rendu d'émission, capture.

Où le temps réel est limité : PC 4K, nulle part (marge ≥ 1,5) ; PC 1080p et 360p en FF1-H, optique
(états jamais vus) ; téléphone, calcul du front sous bridage et à plusieurs capteurs.

## 8. Limites et rejeu

PC partagé (charge 6 à 31 %) ; affinité posée 20 ms après le lancement ; jeux courts ; parts à
20 états/s partout ; LDPC plafonné à 50 hors ligne, 20 en dégradé ; énergie, GPU : NOT RUN. Rejeu :
`scripts/campagne.sh` (variables `VQ_BENCH`, `VQ_EX`, `CAPTURES`, `EXTRAIT`, `OUT`), puis
`resume_stages.py`, `resume_rt.py`, `parts_telephone.py 20261205=<…> 20261210=<…>` (`python -I -X utf8`).

## 9. Téléphone, politique de production active (2026-12-11)

Banc `research/tools/ff1_bench_phone.sh run --extrait NOM` (commit `d949a44` : `stages --skip-policy
les-deux`, `realtime --single-pass`), S24+ branché en USB, écran allumé, posé ; extraits FF1-H de
la séance G sans égaliseur à voisinage ; un fil épinglé par classe de cœurs ; décodage identique au
PC pour chaque classe et chaque réglage (empreintes). MESURE, pièces dans
`data/accel_20261211/telephone/`. « Avec saut » = politique de saut des types hors de portée, celle
du produit en temps réel ; le profil des § 2 à 6 était mesuré saut coupé.

| Extrait | Classe | Total ms par s de flux, sans → avec saut | LDPC sans → avec | Front optique sans → avec | Blocs décodés |
|---|---|---|---|---|---|
| GC-E5p 360p, 30 s | c3 (grand cœur) | 1 788 → 343 (÷ 5,2) | 64,7 % → 56,1 % | 27,2 % → 32,6 % | 540 = 540 |
| | c2 | 3 003 → 571 (÷ 5,3) | 68,4 % → 59,1 % | 24,4 % → 30,3 % | 540 = 540 |
| | c1 | 3 360 → 650 (÷ 5,2) | 68,3 % → 58,5 % | 24,5 % → 30,8 % | 540 = 540 |
| GC-E3 1080p, 20 s | c3 | 1 873 → 564 (÷ 3,3) | 53,8 % → 34,6 % | 36,1 % → 48,4 % | 1 775 = 1 775 |
| | c2 | 3 139 → 863 (÷ 3,6) | 57,6 % → 39,3 % | 33,1 % → 44,9 % | 1 775 = 1 775 |
| | c1 | 3 459 → 965 (÷ 3,6) | 57,6 % → 39,3 % | 33,1 % → 45,1 % | 1 775 = 1 775 |
| GC-E1 4K, 4 s, à froid | c3 | 923 → 924 (aucun saut) | 17,7 % | 60,7 % | 2 435 = 2 435 |
| | c2 | 1 478 → 1 472 | 20,1 % | 59,1 % | 2 435 = 2 435 |
| | c1 | 1 654 → 1 654 | 20,0 % | 59,2 % | 2 435 = 2 435 |
| GC-E1 4K, après 300 s de charge sur 5 fils | c3 | 1 385 (× 1,50 contre le froid) | 17,6 % | 61,0 % | 2 435 = 2 435 |
| | c2 | 1 680 (× 1,14) | 20,0 % | 59,4 % | 2 435 = 2 435 |

Temps réel, une passe sans boucle (REJEU cadencé ×1, 2 fronts, 1 étalonnage, 2 LDPC) :

| Extrait | Politique | États clos / décodés | Abandonnés | États sautés | LDPC plafonné | Fils occupés | État p95 |
|---|---|---|---|---|---|---|---|
| GC-E5p | active | 281 / 281 | 0 | 319 | 2 | 1,15 | 256,5 ms |
| GC-E5p | coupée | 600 / 600 | 0 | 0 | 4 | 2,55 | 230,5 ms |
| GC-E3 | active | 272 / 272 | 0 | 128 | 1 | 1,35 | 262,1 ms |
| GC-E3 | coupée | 400 / 400 | 0 | 0 | 3 | 2,62 | 235,9 ms |
| GC-E1 à froid | active | 80 / 80 | 0 | 0 | 2 | 1,70 | 164,9 ms |
| GC-E1 à chaud | active | 79 / 79 (1 jamais vu) | 0 | 0 | 0 | 2,31 | 238,0 ms |
| GC-E1 à chaud | coupée | 80 / 80 | 0 | 0 | 1 | 2,20 | 218,0 ms |

- **Le saut existant fait l'essentiel du gain en réception dégradée** : calcul divisé par 5,2 à 5,3
  en 360p et par 3,3 à 3,6 en 1080p, à blocs décodés identiques ; fils occupés en temps réel
  divisés par 2 environ. Le « calcul perdu » du § 7 valait pour le saut coupé.
- **Avec le saut, le premier poste en 1080p dégradé devient le front optique** (45 à 48 %) ; le LDPC
  restant (35 à 39 %, et 56 à 59 % en 360p sur un total de 0,34 à 0,65 cœur) vient des états sondés
  des types hors de portée, à 50 itérations par bloc.
- Le téléphone tient ces trois extraits en temps réel même saut coupé (0 abandon), avec 2,6 fils.
- FF1-H en 4K : même profil que FF1 code 3 du § 6 (front optique 59 à 61 %, LDPC 18 à 20 %).
- À chaud (état thermique 1 en fin de mesure, batterie 37,8 °C ; débit de la charge de chauffe
  passé de 176 à 113 Mbit/s) : grand cœur × 1,50, cœurs c2 × 1,14 ; parts par étage inchangées ;
  temps réel 4K tenu avec 2,2 à 2,3 fils.
- Collecteur multicapteur sur l'appareil (`run --multi`, rejeu sans cadence, 1, 2, 3 sources 720p,
  fichier reconstruit) : 229, 83 et 71 µs par état en moyenne, 42 à 67 ms cumulés pour des rejeux
  de 7 à 15 s (CALCUL : moins de 1 %) ; PC : 29 à 51 µs (§ 4). La fusion n'est pas un goulot. Le
  texte « REJEU hors ligne sur PC » de la sortie est le libellé fixe de l'exemple.
- Indicateur à revoir (DIAGNOSTIC) : le pipeline compte les états sautés parmi les « jamais vus »,
  donc `realtime_held` est faux dès qu'un type est sauté, même sans aucune perte.
- Limites : extraits courts (4 à 30 s), une passe de temps réel par réglage, sans égaliseur, caméra
  arrêtée ; petits cœurs (c0) non mesurés ; charge de chauffe limitée à l'état thermique 1 ;
  multicapteur cadencé sur l'appareil NOT RUN.
