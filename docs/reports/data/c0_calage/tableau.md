# Tables du rapport C0_calage (régénérées par tableau.py ; ne pas éditer à la main)

Téléphone TENU À LA MAIN pendant toute la séance : chaque rafale est une prise distincte ; décodage hors ligne. Nombres à la française (virgule décimale).

Récepteurs = modes de capture du même appareil, en séquence ; ils diffèrent aussi par le traitement d'image du téléphone (mention de l'ADR 0013 D5). Écart à D5 : téléphone tenu à la main, pas de support ; M4d (D(main) / D(support)) : NOT RUN, aucune prise sur support.

## T1. Étapes filmées et contrôles (MESURE de séance ; pièce seance/etapes.csv)

| étape | début | capture | i/s | images | perdues | contrôle | émetteur | états prolongés (rafale) | écran | mise au point (dpt) | thermique fin | rapatriement (Mio/s) | déchargement (Mio/s) | fast-decode |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A-reglage-cadrage-180110 | 18:01:10 | 1920×1080 | 30 | 32 | 0 | ALERTE | COUVERT | — | 0 | 2,404 | NONE | 9,0 | 3,6 | — |
| A-m1 | 18:01:55 | 3840×2160 | 30 | 374 | 0 | ALERTE | COUVERT | — | 0 | 3,368 | NONE | 13,6 | 3,1 | — |
| A-m5 | 18:02:32 | 2560×1440 | 30 | 374 | 0 | ALERTE | COUVERT | — | 0 | 3,328 | NONE | 20,3 | 3,7 | — |
| A-m3 | 18:03:09 | 1920×1080 | 30 | 374 | 0 | ALERTE | COUVERT | — | 0 | 3,423 | NONE | 14,2 | 3,1 | — |
| A-m6 | 18:03:46 | 1280×720 | 30 | 374 | 0 | ALERTE | COUVERT | — | 0 | 3,572 | NONE | 10,3 | 3,0 | — |
| A-d3 | 18:04:23 | 1920×1080 | 30 | 386 | 0 | ALERTE | COUVERT | — | 0 | 3,382 | NONE | 20,6 | 3,4 | — |
| A-d6 | 18:05:01 | 1280×720 | 30 | 386 | 0 | ALERTE | COUVERT | — | 0 | 3,319 | NONE | 15,2 | 3,5 | — |
| F-r6 | 18:34:38 | 3840×2160 | 30 | 932 | 0 | OK | COUVERT | 0 / 621 | 0 | 3,748 | NONE | 19,2 | 3,1 | PASS |
| F-t3 | 18:54:50 | 1920×1080 | 30 | 932 | 0 | OK | COUVERT | 4 / 621 | 0 | 3,065 | LIGHT | 16,1 | 3,4 | PASS |
| F-z3 | 18:55:41 | 1920×1080 | 30 | 932 | 0 | ALERTE | COUVERT | 6 / 466 | 0 | 3,183 | LIGHT | 13,9 | 3,5 | INCOMPLETE |
| F-z3b | 18:56:33 | 1920×1080 | 60 | 1862 | 0 | ALERTE | COUVERT | 3 / 465 | 0 | 3,060 | LIGHT | 15,4 | 3,5 | INCOMPLETE |

Non filmées (NOT RUN) : A-d1, A-d5, F-m3, F-z6, F-r1-c0, F-m5, F-z5, F-z6b, A-a2.

CALCUL sur les heures de début : cadrage → F-r6 : 33 min 28 s ; F-r6 → F-t3 : 20 min 12 s.

Copies des bruts sur E: hachées (pièce seance/copies_E.csv) : 10 / 10 identiques au SHA-256 de référence (colonne reference).

## T2. Décodages fast-decode du produit (MESURE de capture décodée hors ligne ; pièce seance/fast_decode.csv)

| étape | décodeur | statut | code | images verr. | états décodés | jamais décodés | blocs décodés | pertes % | pertes % (avec jamais décodés) | itérations | fragments | débit de fichier (Kio/s) | NET calculé (Kio/s) | états/s |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| F-r6 | produit | PASS | 3 | 919 / 932 | 614 | 8 | 35574 / 36226 | 1,7998 | 3,0628 | 6,69 | 96 / 96 | 1 631,1 | 1 602,2 | 20,011 |
| F-r6 | --neighbor-eq | PASS | 3 | 919 / 932 | 614 | 8 | 35577 / 36226 | 1,7915 | 3,0547 | 3,01 | 96 / 96 | 1 634,8 | 1 602,2 | 20,011 |
| F-t3 | produit | PASS | 0 | 932 / 932 | 621 | 0 | 35966 / 36018 | 0,1444 | 0,1444 | 7,96 | 96 / 96 | 857,3 | 783,9 | 19,978 |
| F-t3 | --neighbor-eq | PASS | 0 | 932 / 932 | 621 | 0 | 36018 / 36018 | 0,0000 | 0,0000 | 2,94 | 96 / 96 | 860,3 | 783,9 | 19,978 |
| F-z3 | produit | INCOMPLETE | 0 | 932 / 932 | 466 | 0 | 27025 / 27028 | 0,0111 | 0,0111 | 8,28 | 0 / 96 | — | 588,0 | 14,984 |
| F-z3 | --neighbor-eq | INCOMPLETE | 0 | 932 / 932 | 466 | 0 | 27028 / 27028 | 0,0000 | 0,0000 | 2,83 | 0 / 96 | — | 588,0 | 14,984 |
| F-z3b | produit | INCOMPLETE | 0 | 1862 / 1862 | 466 | 0 | 27028 / 27028 | 0,0000 | 0,0000 | 7,55 | 0 / 96 | — | 588,3 | 14,992 |
| F-z3b | --neighbor-eq | INCOMPLETE | 0 | 1862 / 1862 | 466 | 0 | 27028 / 27028 | 0,0000 | 0,0000 | 2,46 | 0 / 96 | — | 588,3 | 14,992 |

CALCUL (même pièce) : sur F-t3, le fichier a demandé 98 504 symboles neufs (F-t3 en stocke 98 331). Borne : F-z3 décode 466 états × 173 symboles au code 0 = 80 618 symboles au plus (F-z3b : 80 618), moins que les 98 504 nécessaires. Symboles stockés : F-z3 80 436, F-z3b 80 445. NET calculé × 31 s : F-z3 17,8 Mio, F-z3b 17,8 Mio, pour un fichier de 24 Mio. Durée sans perte pour 98 504 symboles à 173 par état et 14,984 états/s : 38,0 s.

CALCUL : rapport des itérations LDPC moyennes sans / avec égaliseur : F-r6 × 2,22 ; F-t3 × 2,71 ; F-z3 × 2,93 ; F-z3b × 3,07.

## T3. K1 : pertes p (% des blocs des états affichés) / NET D5 (Kio/s) par code (CALCUL sur REJEU ; pièces ff1/codes.csv, ff1/k1.csv ; np = non publiable, ε_D5 > 10 %)

Récepteurs = modes de capture du même appareil, en séquence ; ils diffèrent aussi par le traitement d'image du téléphone (mention de l'ADR 0013 D5). Écart à D5 : téléphone tenu à la main, sans support.

| capture | mode | sélection | décodeur | GMI | falaise ≤ 1 % | code 0 | code 1 | code 2 | code 3 | code 4 | code 5 | code 6 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| F-r6 | R1 | toutes | produit | 0,7842 | aucun | 2,412 / 784,8 | 2,950 / 1 193,1 | 3,055 / 1 356,4 | 3,063 / 1 601,3 | 47,623 / np | 75,028 / np | 99,307 / np |
| F-r6 | R1 | toutes | égaliseur | 0,9230 | aucun | 2,412 / 784,8 | 2,650 / 1 193,1 | 2,894 / 1 356,4 | 3,055 / 1 601,3 | 3,055 / 1 791,9 | 3,221 / 1 932,5 | 3,750 / np |
| F-r6 | R1 | sans_incident | produit | 0,7842 (toute la capture ; sans l'incident 0,7956) | 3 | 0,000 / 784,8 | 0,003 / 1 193,1 | 0,000 / 1 356,4 | 0,008 / 1 601,3 | 45,882 / np | 74,198 / np | 99,284 / np |
| F-r6 | R1 | sans_incident | égaliseur | 0,9230 (toute la capture ; sans l'incident 0,9323) | 6 | 0,000 / 784,8 | 0,000 / 1 193,1 | 0,000 / 1 356,4 | 0,000 / 1 601,3 | 0,000 / 1 791,9 | 0,172 / 1 932,5 | 0,719 / 1 991,5 |
| F-t3 | R3 | toutes | produit | 0,4952 | 0 | 0,144 / 783,9 | 99,973 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np |
| F-t3 | R3 | toutes | égaliseur | 0,7528 | 2 | 0,000 / 783,9 | 0,005 / 1 191,8 | 0,174 / 1 354,9 | 8,002 / np | 87,142 / np | 99,234 / np | 99,877 / np |
| F-z3 | R3 | toutes | produit | 0,4890 | 0 | 0,011 / 587,6 | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np |
| F-z3 | R3 | toutes | égaliseur | 0,7696 | 2 | 0,000 / 587,6 | 0,000 / 893,4 | 0,007 / 1 015,6 | 1,182 / 1 199,1 | 82,823 / np | 99,933 / np | 100,000 / np |
| F-z3b | R4 | toutes | produit | 0,5013 | 0 | 0,000 / 588,0 | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np | 100,000 / np |
| F-z3b | R4 | toutes | égaliseur | 0,8054 | 3 | 0,000 / 588,0 | 0,003 / 893,8 | 0,004 / 1 016,2 | 0,076 / 1 199,7 | 24,415 / np | 94,311 / np | 100,000 / np |

GMI de la ligne sans_incident : ff1/k1.csv reprend celle de toute la capture (ff1-run pour le produit) ; la GMI sans l'incident (ff1-edge, deux plages, une cellule sur 4) vient de k4/types_admis.csv. En NET D5 à ε = 10 % fixe, la perte n'intervient que par le seuil ε_D5 ≤ 10 % : pour F-r6 sans_incident, la cadence reste celle de toute la rafale (622 états en 31,1 s) ; à cadence réelle, voir k4/resume_k4.txt § 2 bis.

## T4. GMI par capture et gain de l'égaliseur (REJEU ; rapport : CALCUL ; pièce ff1/captures.csv)

| capture | mode | échelle médiane (unité de la capture) | échelle médiane éq. 4K (CALCUL) | GMI produit (ff1-run, toutes cellules) | GMI produit (ff1-edge, une cellule sur 4) | GMI égaliseur (ff1-edge, une cellule sur 4) | gain (égaliseur ff1-edge / produit ff1-run) | gain à échantillon égal (ff1-edge / ff1-edge) | R* produit (Kio/s) | R* égaliseur (Kio/s) |
|---|---|---|---|---|---|---|---|---|---|---|
| F-r6 | R1 | 1,0407 (MESURE) | 1,0407 | 0,7842 | 0,7874 | 0,9230 | × 1,177 | × 1,172 | 1 606,4 | 1 890,7 |
| F-t3 | R3 | 0,4951 (MESURE) | 0,9902 | 0,4952 | 0,4951 | 0,7528 | × 1,520 | × 1,521 | 1 014,4 | 1 542,0 |
| F-z3 | R3 | 0,4956 (MESURE) | 0,9912 | 0,4890 | 0,4890 | 0,7696 | × 1,574 | × 1,574 | 1 001,7 | 1 576,4 |
| F-z3b | R4 | 0,4952 (MESURE) | 0,9904 | 0,5013 | 0,5013 | 0,8054 | × 1,607 | × 1,607 | 1 026,9 | 1 649,8 |
| F-r6_x2_s0 | R1÷2 | 0,5204 (REJEU réduit) | 1,0408 | 0,4985 | 0,4985 | 0,7894 | × 1,584 | × 1,584 | 1 021,1 | 1 617,0 |
| F-r6_x2_s0.4 | R1÷2 | 0,5204 (REJEU réduit) | 1,0408 | 0,4550 | 0,4550 | 0,7694 | × 1,691 | × 1,691 | 932,0 | 1 576,0 |
| F-r6_x2_s0.8 | R1÷2 | 0,5203 (REJEU réduit) | 1,0406 | 0,2046 | 0,2047 | 0,4260 | × 2,082 | × 2,081 | 419,1 | 872,6 |

Échelle : pixels capteur par pixel d'écran dans l'image de la capture ; éq. 4K = × 3840 / largeur (× 2 pour 1920 × 1080 et pour les rejeux ÷2). L'échelle des rejeux réduits est lue sur l'image réduite (REJEU), pas mesurée sur une capture physique.

R* = 2 048,4 × GMI Kio/s : repère du plan § 0, jamais critère (CALCUL).

CALCUL, 60 contre 30 i/s (F-z3b contre F-z3) : GMI du produit +2,5 %, GMI de l'égaliseur +4,7 %.

eᵢ = Dᵢ / R*ᵢ (ADR 0013 D1), avec Dᵢ = NET D5 au code de la falaise K1 (CALCUL sur REJEU ; pièces ff1/codes.csv, ff1/k1.csv, ff1/captures.csv, k4/types_admis.csv ; eᵢ > 1 est possible et se dit ; en sélection sans_incident, Dᵢ garde la cadence de toute la rafale, voir k4/resume_k4.txt § 2 bis) :

| capture | sélection | décodeur | code de la falaise | Dᵢ = NET D5 (Kio/s) | GMI | R*ᵢ (Kio/s) | eᵢ |
|---|---|---|---|---|---|---|---|
| F-r6 | toutes | produit | aucun | — | 0,7842 (toute la capture) | 1 606,4 | — (aucun code ≤ 1 %) |
| F-r6 | toutes | égaliseur | aucun | — | 0,9230 (toute la capture) | 1 890,7 | — (aucun code ≤ 1 %) |
| F-r6 | sans_incident | produit | 3 | 1 601,3 | 0,7956 (sans l'incident, k4/types_admis.csv) | 1 629,7 | 0,983 |
| F-r6 | sans_incident | égaliseur | 6 | 1 991,5 | 0,9323 (sans l'incident, k4/types_admis.csv) | 1 909,7 | 1,043 |
| F-t3 | toutes | produit | 0 | 783,9 | 0,4952 (toute la capture) | 1 014,4 | 0,773 |
| F-t3 | toutes | égaliseur | 2 | 1 354,9 | 0,7528 (toute la capture) | 1 542,0 | 0,879 |
| F-z3 | toutes | produit | 0 | 587,6 | 0,4890 (toute la capture) | 1 001,7 | 0,587 |
| F-z3 | toutes | égaliseur | 2 | 1 015,6 | 0,7696 (toute la capture) | 1 576,4 | 0,644 |
| F-z3b | toutes | produit | 0 | 588,0 | 0,5013 (toute la capture) | 1 026,9 | 0,573 |
| F-z3b | toutes | égaliseur | 3 | 1 199,7 | 0,8054 (toute la capture) | 1 649,8 | 0,727 |
| F-r6_x2_s0 | toutes | produit | aucun | — | 0,4985 (toute la capture) | 1 021,1 | — (aucun code ≤ 1 %) |
| F-r6_x2_s0 | toutes | égaliseur | aucun | — | 0,7894 (toute la capture) | 1 617,0 | — (aucun code ≤ 1 %) |
| F-r6_x2_s0 | sans_incident | produit | 0 | 784,8 | 0,4985 (toute la capture, non recalculée sans l'incident) | 1 021,1 | 0,769 |
| F-r6_x2_s0 | sans_incident | égaliseur | 3 | 1 601,3 | 0,7894 (toute la capture, non recalculée sans l'incident) | 1 617,0 | 0,990 |
| F-r6_x2_s0.4 | toutes | produit | aucun | — | 0,4550 (toute la capture) | 932,0 | — (aucun code ≤ 1 %) |
| F-r6_x2_s0.4 | toutes | égaliseur | aucun | — | 0,7694 (toute la capture) | 1 576,0 | — (aucun code ≤ 1 %) |
| F-r6_x2_s0.4 | sans_incident | produit | 0 | 784,8 | 0,4550 (toute la capture, non recalculée sans l'incident) | 932,0 | 0,842 |
| F-r6_x2_s0.4 | sans_incident | égaliseur | 2 | 1 356,4 | 0,7694 (toute la capture, non recalculée sans l'incident) | 1 576,0 | 0,861 |
| F-r6_x2_s0.8 | toutes | produit | aucun | — | 0,2046 (toute la capture) | 419,1 | — (aucun code ≤ 1 %) |
| F-r6_x2_s0.8 | toutes | égaliseur | aucun | — | 0,4260 (toute la capture) | 872,6 | — (aucun code ≤ 1 %) |

## T5. K2, FF1 : F-r6 réduite ÷2 contre F-t3 directe (REJEU ; pièces ff1/k2.csv, ff1/captures.csv)

| rejeu | σ (px) | sélection | décodeur | GMI rejeu / directe (écart) | écarts de pertes codes 0 à 4 (points) | classement identique | K2 tenu |
|---|---|---|---|---|---|---|---|
| F-r6_x2_s0 | 0,0 | toutes | produit | 0,4985 / 0,4952 (+0,7 %) | +1,63 ; -7,66 ; +0,00 ; +0,00 ; +0,00 | NON | NON |
| F-r6_x2_s0 | 0,0 | toutes | égaliseur | 0,7894 / 0,7528 (+4,9 %) | +1,77 ; +1,76 ; +1,59 ; -5,86 ; -40,83 | NON | NON |
| F-r6_x2_s0 | 0,0 | sans_incident | produit | 0,4985 / 0,4952 (+0,7 %) | +0,03 ; -7,90 ; +0,00 ; +0,00 ; +0,00 | oui | NON |
| F-r6_x2_s0 | 0,0 | sans_incident | égaliseur | 0,7894 / 0,7528 (+4,9 %) | +0,17 ; +0,16 ; -0,01 ; -7,66 ; -42,23 | NON | NON |
| F-r6_x2_s0.4 | 0,4 | toutes | produit | 0,4550 / 0,4952 (-8,1 %) | +1,96 ; +0,02 ; +0,00 ; +0,00 ; +0,00 | NON | NON |
| F-r6_x2_s0.4 | 0,4 | toutes | égaliseur | 0,7694 / 0,7528 (+2,2 %) | +1,93 ; +1,92 ; +1,76 ; -4,26 ; -23,72 | NON | NON |
| F-r6_x2_s0.4 | 0,4 | sans_incident | produit | 0,4550 / 0,4952 (-8,1 %) | +0,35 ; +0,02 ; +0,00 ; +0,00 ; +0,00 | oui | oui |
| F-r6_x2_s0.4 | 0,4 | sans_incident | égaliseur | 0,7694 / 0,7528 (+2,2 %) | +0,33 ; +0,33 ; +0,16 ; -6,14 ; -24,59 | oui | NON |
| F-r6_x2_s0.8 | 0,8 | toutes | produit | 0,2046 / 0,4952 (-58,7 %) | +99,86 ; +0,03 ; +0,00 ; +0,00 ; +0,00 | NON | NON |
| F-r6_x2_s0.8 | 0,8 | toutes | égaliseur | 0,4260 / 0,7528 (-43,4 %) | +18,28 ; +100,00 ; +99,83 ; +92,00 ; +12,86 | NON | NON |
| F-r6_x2_s0.8 | 0,8 | sans_incident | produit | 0,2046 / 0,4952 (-58,7 %) | +99,86 ; +0,03 ; +0,00 ; +0,00 ; +0,00 | NON | NON |
| F-r6_x2_s0.8 | 0,8 | sans_incident | égaliseur | 0,4260 / 0,7528 (-43,4 %) | +15,93 ; +100,00 ; +99,83 ; +92,00 ; +12,86 | NON | NON |

Écart de pose (captures.csv) : échelle médiane de la F-r6 réduite 0,5204 (REJEU, lue sur l'image réduite ; = 1,0407 / 2 en éq. 4K : 1,0408) contre 0,4951 pour F-t3 (MESURE ; éq. 4K 0,9902), soit +5,1 % (CALCUL) ; deux prises à la main.

Sélection sans_incident : les pertes du rejeu réduit sont recomptées sans les 20 états, mais sa GMI (colonne « GMI rejeu ») reste celle de toute la capture réduite (non recalculée).

## T6. K2, volet labo (lecture ADAPTÉE : I dure ± 10 %, blocs RS ± 2 points, classement ; REJEU NON VALIDÉ ; pièce labo/validation_rejeu_resume.csv)

| source | ÷ | facteur | σ | tons | cible directe | écart d'échelle % | écart médian de I % | écart absolu max de I % | blocs max (points) | classement | lecture |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A-m1 | 1,5 | nominal | 0,0 | srgb | A-m5 | +1,39 | -0,8 | 7,6 | 1,44 | 7/9 | ne tient pas : classement différent |
| A-m1 | 1,5 | nominal | 0,4 | srgb | A-m5 | +1,39 | -2,3 | 9,4 | 1,44 | 7/9 | ne tient pas : classement différent |
| A-m1 | 1,5 | nominal | 0,8 | srgb | A-m5 | +1,39 | -15,7 | 49,8 | 51,27 | 7/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 2 | nominal | 0,0 | srgb | A-m3 | -1,20 | -1,4 | 8,7 | 1,39 | 9/9 | tiendrait |
| A-m1 | 2 | nominal | 0,4 | srgb | A-m3 | -1,20 | -4,0 | 15,6 | 3,22 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m1 | 2 | nominal | 0,8 | srgb | A-m3 | -1,20 | -31,6 | 63,3 | 100,00 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 3 | nominal | 0,0 | srgb | A-m6 | -3,35 | +0,7 | 26,1 | 13,21 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m1 | 3 | nominal | 0,4 | srgb | A-m6 | -3,35 | -2,4 | 18,0 | 13,49 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 3 | nominal | 0,8 | srgb | A-m6 | -3,35 | -49,2 | 79,4 | 11,45 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m3 | 1,5 | nominal | 0,0 | srgb | A-m6 | -2,17 | +0,4 | 18,8 | 14,31 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m3 | 1,5 | nominal | 0,4 | srgb | A-m6 | -2,18 | -1,9 | 25,5 | 14,31 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m3 | 1,5 | nominal | 0,8 | srgb | A-m6 | -2,18 | -47,2 | 79,2 | 12,67 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-d3 | 1,5 | nominal | 0,0 | srgb | A-d6 | +1,78 | +4,3 | 21,8 | 1,52 | 13/14 | ne tient pas : I hors ± 10 %, classement différent |
| A-d3 | 1,5 | nominal | 0,4 | srgb | A-d6 | +1,78 | -1,8 | 10,2 | 1,01 | 13/14 | ne tient pas : I hors ± 10 %, classement différent |
| A-d3 | 1,5 | nominal | 0,8 | srgb | A-d6 | +1,78 | -51,4 | 75,2 | 30,81 | 13/14 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 2 | nominal | 0,0 | srgb | A-d3 | +2,01 | -0,0 | 18,4 | 0,69 | 9/9 | ne tient pas : I hors ± 10 % |
| A-m1 | 2 | nominal | 0,4 | srgb | A-d3 | +2,01 | -0,5 | 13,2 | 1,13 | 9/9 | ne tient pas : I hors ± 10 % |
| A-m1 | 2 | nominal | 0,8 | srgb | A-d3 | +2,01 | -28,2 | 62,0 | 99,75 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 3 | nominal | 0,0 | srgb | A-d6 | +3,82 | +9,2 | 40,1 | 2,07 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 3 | nominal | 0,4 | srgb | A-d6 | +3,82 | +3,2 | 17,6 | 0,86 | 9/9 | ne tient pas : I hors ± 10 % |
| A-m1 | 3 | nominal | 0,8 | srgb | A-d6 | +3,82 | -43,6 | 74,7 | 5,25 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 1,5 | nominal | 0,0 | ramp | A-m5 | +1,39 | -1,9 | 8,1 | 1,59 | 7/9 | ne tient pas : classement différent |
| A-m1 | 2 | nominal | 0,0 | ramp | A-m3 | -1,20 | -3,0 | 10,6 | 2,29 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m1 | 3 | nominal | 0,0 | ramp | A-m6 | -3,35 | -0,4 | 20,2 | 13,83 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-m1 | 2 | nominal | 0,0 | ramp | A-d3 | +2,01 | -0,1 | 11,5 | 0,49 | 9/9 | ne tient pas : I hors ± 10 % |
| A-m1 | 3 | nominal | 0,0 | ramp | A-d6 | +3,83 | +3,9 | 27,0 | 0,96 | 9/9 | ne tient pas : I hors ± 10 % |
| A-m1 | 1,5208 | apparié à l'échelle mesurée | 0,0 | srgb | A-m5 | -0,03 | -1,0 | 8,0 | 1,59 | 7/9 | ne tient pas : classement différent |
| A-m1 | 1,976 | apparié à l'échelle mesurée | 0,0 | srgb | A-m3 | -0,08 | -2,4 | 11,2 | 2,49 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m1 | 2,8995 | apparié à l'échelle mesurée | 0,0 | srgb | A-m6 | -0,08 | +0,7 | 25,7 | 13,54 | 9/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points |
| A-m3 | 1,4674 | apparié à l'échelle mesurée | 0,0 | srgb | A-m6 | -0,02 | +0,3 | 17,9 | 14,35 | 8/9 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |
| A-d3 | 1,5267 | apparié à l'échelle mesurée | 0,0 | srgb | A-d6 | -0,09 | +1,1 | 10,8 | 2,02 | 13/14 | ne tient pas : I hors ± 10 %, blocs hors ± 2 points, classement différent |

Plancher entre deux captures DIRECTES à la main du même mode (MESURE ; classes à I ≥ 0,05 ; CALCUL des statistiques ; pièce labo/repetabilite_rafales.csv ; échelles dans l'unité de la capture) :

| paire | échelles des deux prises (écart) | classes | écart absolu médian de I % | écart absolu max % | classe de l'écart max | part à ± 10 % | blocs, écart max (points) |
|---|---|---|---|---|---|---|---|
| A-m3 / A-d3 | 0,5257 / 0,5092 (+3,2 %) | 27 | 2,0 | 15,9 | mix248-equi-rs 2px | 88,9 | 2,09 |
| A-m6 / A-d6 | 0,3583 / 0,3335 (+7,4 %) | 25 | 3,6 | 41,6 | p1d3-c1-rs E1 | 72,0 | 14,35 |

Même réglage (A-m1 ÷2, σ = 0, sRGB) contre les deux prises directes 1080p (REJEU NON VALIDÉ ; pièce labo/validation_rejeu_resume.csv) : contre A-m3 (échelle 0,5257) écart absolu max de I 8,7 %, « tiendrait » ; contre A-d3 (échelle 0,5092) 18,4 %, « ne tient pas : I hors ± 10 % ».

## T7. Échelle de l'écran par rafale, en équivalent 4K (MESURE ; pièce geometrie/champ_modes.csv)

| rafale | mode | début | médiane | min | max | mise au point (dpt) |
|---|---|---|---|---|---|---|
| cadrage | 1920x1080@30 | 1,0231 | 1,0252 | 1,0217 | 1,0285 | 2,404 |
| A-m1 | 3840x2160@30 | 1,0591 | 1,0389 | 1,0338 | 1,0616 | 3,368 |
| A-m5 | 2560x1440@30 | 1,0246 | 1,0246 | 1,0229 | 1,0277 | 3,328 |
| A-m3 | 1920x1080@30 | 1,0484 | 1,0515 | 1,0475 | 1,0566 | 3,423 |
| A-m6 | 1280x720@30 | 1,0845 | 1,0749 | 1,0699 | 1,0868 | 3,572 |
| A-d3 | 1920x1080@30 | 1,0268 | 1,0184 | 1,0133 | 1,0273 | 3,382 |
| A-d6 | 1280x720@30 | 1,0039 | 1,0006 | 0,9985 | 1,0052 | 3,319 |
| F-r6 | 3840x2160@30 | 1,0886 | 1,0407 | 1,0273 | 1,0940 | 3,748 |
| F-t3 | 1920x1080@30 | 1,0230 | 0,9902 | 0,9826 | 1,0268 | 3,065 |
| F-z3 | 1920x1080@30 | 0,9913 | 0,9912 | 0,9884 | 0,9968 | 3,183 |
| F-z3b | 1920x1080@60 | 0,9926 | 0,9904 | 0,9844 | 0,9932 | 3,060 |

Dérive pendant les rafales FF1 (MESURE, moyennes à ± 0,25 s ; pièce geometrie/derive.csv) :

| rafale | début | 5 s | 10 s | 20 s | fin | écart fin / début % |
|---|---|---|---|---|---|---|
| F-r6 | 1,0886 | 1,0693 | 1,0683 | 1,0406 | 1,0322 | -5,17 |
| F-t3 | 1,0230 | 1,0011 | 0,9958 | 0,9912 | 0,9889 | -3,34 |
| F-z3 | 0,9913 | 0,9935 | 0,9938 | 0,9910 | 0,9924 | +0,12 |
| F-z3b | 0,9926 | 0,9895 | 0,9903 | 0,9901 | 0,9877 | -0,49 |

Mouvement de la main (MESURE ; flou de bougé : CALCUL ; pièce geometrie/bouge.csv) :

| rafale | étendue d'échelle (moy./s) % | étendue centre x (px éq. 4K) | étendue centre y | rotation (°) | vitesse centre max (px éq. 4K/s) | vitesse d'échelle max (%/s) | flou de bougé max à 8 ms (cellules) | résidu de recalage médian (px) |
|---|---|---|---|---|---|---|---|---|
| cadrage | 0,30 | — | — | — | — | 2,65 | — | 0,924 |
| A-m1 | 2,33 | 54,7 | 55,1 | -0,76 à -0,07 | 234,0 | 6,57 | 0,91 | 1,276 |
| A-m5 | 0,34 | 27,1 | 26,8 | -0,20 à -0,02 | 91,2 | 1,86 | 0,35 | 0,869 |
| A-m3 | 0,60 | 39,4 | 35,7 | 0,23 à 0,45 | 189,3 | 3,71 | 0,72 | 0,791 |
| A-m6 | 1,24 | 29,4 | 59,8 | -0,04 à 0,24 | 269,1 | 11,70 | 1,00 | 0,634 |
| A-d3 | 1,13 | 49,4 | 51,7 | -0,19 à 0,34 | 287,7 | 2,64 | 1,13 | 0,640 |
| A-d6 | 0,45 | 60,9 | 44,5 | -0,56 à -0,10 | 440,9 | 4,95 | 1,76 | 0,414 |
| F-r6 | 4,85 | 46,7 | 114,3 | -0,01 à 0,68 | 273,7 | 8,19 | 1,04 | 1,507 |
| F-t3 | 3,02 | 120,8 | 102,6 | -0,22 à 0,87 | 479,6 | 6,08 | 1,90 | 0,600 |
| F-z3 | 0,65 | 49,8 | 68,6 | -0,35 à 0,05 | 213,0 | 4,82 | 0,86 | 0,637 |
| F-z3b | 0,55 | 48,9 | 51,8 | 0,34 à 0,59 | 193,7 | 4,88 | 0,78 | 0,680 |

Règles proposées (CALCUL et PROPOSITION ; HYPOTHÈSE sténopé ; pièce geometrie/regles.csv) :

| règle | grandeur | valeur | rafale limitante | échelle de cadrage admise |
|---|---|---|---|---|
| main | marge du carré noir exigée 0 px éq. 4K | 0,9794 | F-r6 | 1,0041 |
| main | marge du carré noir exigée 10 px éq. 4K | 0,9703 | F-r6 | 0,9947 |
| main | marge du carré noir exigée 20 px éq. 4K | 0,9613 | F-r6 | 0,9855 |
| main | marge du carré noir exigée 40 px éq. 4K | 0,9431 | F-r6 | 0,9669 |
| bouge_main | plus petite étendue d'échelle (moyennes par seconde) d'une rafale à la main, % | 0,34 | A-m5 | — |
| bouge_main | plus grande étendue d'échelle (moyennes par seconde) d'une rafale à la main, % | 4,85 | F-r6 | — |
| bouge_main | plus petite étendue du centre (max de x, y) d'une rafale à la main, px éq. 4K | 27,10 | A-m5 | — |

Synchronisation, critère du lot A2 (verrou ≥ 95 % des images, bandeau lu sur ≥ 95 % des états ; MESURE ; pièce geometrie/synchro.csv) :

| rafale | capture | i/s | images verrouillées | états lus | critère tenu |
|---|---|---|---|---|---|
| cadrage | 1920x1080 | 30 | 32 / 32 (100,00 %) | 12 / 12 (100,00 %) | oui |
| A-m1 | 3840x2160 | 30 | 374 / 374 (100,00 %) | 186 / 186 (100,00 %) | oui |
| A-m5 | 2560x1440 | 30 | 374 / 374 (100,00 %) | 187 / 187 (100,00 %) | oui |
| A-m3 | 1920x1080 | 30 | 374 / 374 (100,00 %) | 187 / 187 (100,00 %) | oui |
| A-m6 | 1280x720 | 30 | 358 / 374 (95,72 %) | 183 / 187 (97,86 %) | oui |
| A-d3 | 1920x1080 | 30 | 386 / 386 (100,00 %) | 193 / 193 (100,00 %) | oui |
| A-d6 | 1280x720 | 30 | 386 / 386 (100,00 %) | 193 / 193 (100,00 %) | oui |
| F-r6 | 3840x2160 | 30 | 919 / 932 (98,61 %) | 615 / 621 (99,03 %) | oui |
| F-t3 | 1920x1080 | 30 | 932 / 932 (100,00 %) | 621 / 621 (100,00 %) | oui |
| F-z3 | 1920x1080 | 30 | 932 / 932 (100,00 %) | 466 / 466 (100,00 %) | oui |
| F-z3b | 1920x1080 | 60 | 1862 / 1862 (100,00 %) | 466 / 465 (100,22 %) | oui |

F-z3b : 466 compteurs lus pour 465 états de rafale selon tx_check.json, soit 100,22 % ; selon geometrie/synthese.txt (point e), un état de bord est compté en plus par le décodeur (explication non revérifiée ici) ; le critère se lit « 100 % ». R5 (F-z6, F-z6b) : NOT RUN, non filmées ; décision reportée, R5 n'est ni confirmé ni retiré des récepteurs de référence.

États de F-r6 perdus en entier (CALCUL sur MESURE ; pièce geometrie/etats_perdus.csv) : 19 ; rangs 0, 1, 214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 230.

## T8. Labo, famille m : débit utile RS(255,191) dur en Kio/s (MESURE ; pièce labo/multirecepteurs_m.csv)

| émission | modulation | ÷1 (A-m1, 4K) | ÷1,5 (A-m5) | ÷2 (A-m3) | ÷3 (A-m6) |
|---|---|---|---|---|---|
| p1d2-c2-rs | haar_p1 | 80,1 | 79,7 | 83,3 | 70,1 |
| mix248-prop-rs | binary_mix | 36,4 | 35,4 | 34,7 | 25,0 |
| mix248-equi-rs | binary_mix | 68,5 | 67,5 | 68,3 | 38,8 |
| mix248-prop-b-rs | binary_mix | 96,3 | 84,2 | 76,6 | 26,9 |
| p1d3-c1-rs | haar_p1 | 79,6 | 76,1 | 81,9 | 76,4 |
| p1d3-c1-fins-rs | haar_p1 | 10,0 | 2,4 | 3,3 | 0,0 |
| mix1248-prop-rs | binary_mix | 28,0 | 27,1 | 27,3 | 27,2 |
| bin-c4-rs | binary | 369,5 | 364,5 | 369,8 | 1,7 |
| bin-c8-rs | binary | 90,4 | 88,7 | 90,4 | 84,9 |

Meilleure émission Haar contre meilleure non Haar (MESURE ; pièce labo/haar_contre_autres.csv) :

| rafale | critère | meilleure Haar (Kio/s) | meilleure non Haar (Kio/s) | rapport |
|---|---|---|---|---|
| A-m1 | information | p1d3-c1-fins-rs 586,4 | bin-c4-rs 503,9 | 1,164 |
| A-m1 | utile RS dur | p1d2-c2-rs 80,1 | bin-c4-rs 369,5 | 0,217 |
| A-m5 | information | p1d3-c1-fins-rs 524,1 | bin-c4-rs 500,8 | 1,047 |
| A-m5 | utile RS dur | p1d2-c2-rs 79,7 | bin-c4-rs 364,5 | 0,219 |
| A-m3 | information | p1d3-c1-fins-rs 482,1 | bin-c4-rs 504,3 | 0,956 |
| A-m3 | utile RS dur | p1d2-c2-rs 83,3 | bin-c4-rs 369,8 | 0,225 |
| A-m6 | information | p1d3-c1-fins-rs 335,8 | bin-c4-rs 472,5 | 0,711 |
| A-m6 | utile RS dur | p1d3-c1-rs 76,4 | bin-c8-rs 84,9 | 0,900 |
| A-d3 | information | p1d2-c1-forts 800,6 | bin-c2-rs 1 016,9 | 0,787 |
| A-d3 | utile RS dur | p0-c2-rs 315,4 | bin-c4-rs 368,9 | 0,855 |
| A-d6 | information | p0-c2 397,7 | pam8-c4 503,1 | 0,791 |
| A-d6 | utile RS dur | p1d2-c2-rs 77,6 | bin-c8-rs 90,4 | 0,859 |

Haar devant dans 2 couples (rafale, critère) sur 12 (CALCUL, même pièce).

K12 (a) et P4 (MESURE ; pièce labo/k12_surface.csv) :

| rafale | 2 px | 4 px | I 2 px | I 4 px | rapport par surface (I) | rapport (GMI) | K12 (a) | P4 | statut |
|---|---|---|---|---|---|---|---|---|---|
| A-d3 | bin-c2/* | bin-c4/* | 0,4980 | 0,9986 | 1,995 | 1,956 | ne réfute pas | HORS (au-dessus) | MESURE (prise à la main) |
| A-d3 | bin-c2-rs/* | bin-c4-rs/* | 0,5099 | 0,9989 | 2,042 | 2,008 | ne réfute pas | HORS (au-dessus) | MESURE (prise à la main) |
| A-m3 | bin-c2-rs/* | bin-c4-rs/* | — | — | — | — | — | — | NOT RUN (condition absente de la campagne filmée) |
| A-m3 | mix248-prop-rs/2px | mix248-prop-rs/4px | 0,1737 | 0,8703 | 0,799 | — | hors K12 (classes d'un mélange, pas un binaire 2 px) | hors P4 | MESURE (prise à la main) |
| A-m3 | mix248-equi-rs/2px | mix248-equi-rs/4px | 0,1714 | 0,8603 | 0,797 | — | hors K12 (classes d'un mélange, pas un binaire 2 px) | hors P4 | MESURE (prise à la main) |
| A-m3 | mix248-prop-b-rs/2px | mix248-prop-b-rs/4px | 0,1769 | 0,8384 | 0,844 | — | hors K12 (classes d'un mélange, pas un binaire 2 px) | hors P4 | MESURE (prise à la main) |
| A-m3 | mix1248-prop-rs/2px | mix1248-prop-rs/4px | 0,2097 | 0,9134 | 0,919 | — | hors K12 (classes d'un mélange, pas un binaire 2 px) | hors P4 | MESURE (prise à la main) |
| A-d3 | mix248-prop/2px | mix248-prop/4px | 0,1651 | 0,8526 | 0,775 | — | hors K12 (classes d'un mélange, pas un binaire 2 px) | hors P4 | MESURE (prise à la main) |
| A-d6 | bin-c2/* | bin-c4/* | 0,2022 | 0,8840 | 0,915 | 0,906 | hors K12 (pas R3) | hors P4 (pas R3) | MESURE (prise à la main) |
| A-d6 | bin-c2-rs/* | bin-c4-rs/* | 0,2029 | 0,8880 | 0,914 | 0,908 | hors K12 (pas R3) | hors P4 (pas R3) | MESURE (prise à la main) |

Alertes des rafales du labo (CALCUL sur MESURE ; pièce labo/alertes_par_etape.csv) :

| rafale | états prolongés (passage) | rafraîchissements manqués | rendu max (ms) | images non identifiées | états propres (vqlab) | images à 3 marqueurs | images non verrouillées |
|---|---|---|---|---|---|---|---|
| A-m1 | 8/397 | 9 | 32,5 | 21 / 374 | 185 / 186 | 0 | 0 |
| A-m5 | 7/397 | 7 | 32,8 | 51 / 374 | 130 / 187 | 0 | 0 |
| A-m3 | 11/397 | 11 | 33,2 | 2 / 374 | 182 / 187 | 52 | 0 |
| A-m6 | 9/397 | 9 | 32,3 | 96 / 374 | 120 / 187 | 166 | 16 |
| A-d3 | 7/412 | 7 | 28,6 | 135 / 386 | 187 / 193 | 0 | 0 |
| A-d6 | 6/412 | 6 | 29,2 | 0 / 386 | 190 / 193 | 0 | 0 |

## T9. K4 : types admis (D2.8 : perte ≤ 0,1 % ET R / GMI ≤ 0,80 ; CALCUL sur REJEU ; pièce k4/types_admis.csv)

| capture | mode | sélection | décodeur | GMI | admis par R / GMI seul | admis par D2.8 |
|---|---|---|---|---|---|---|
| F-t3 | R3 | toutes | produit | 0,4952 | 0 | aucun |
| F-t3 | R3 | toutes | égaliseur | 0,7528 | 0, 1, 2 | 0, 1 |
| F-r6 | R1 | toutes | produit | 0,7842 | 0, 1, 2 | aucun |
| F-r6 | R1 | toutes | égaliseur | 0,9230 | 0, 1, 2, 3 | aucun |
| F-r6 | R1 | sans_incident | produit | 0,7956 | 0, 1, 2 | 0, 1, 2 |
| F-r6 | R1 | sans_incident | égaliseur | 0,9323 | 0, 1, 2, 3 | 0, 1, 2, 3 |
| F-z3 | R3 tenue 8 (information) | toutes | produit | 0,4890 | 0 | 0 |
| F-z3 | R3 tenue 8 (information) | toutes | égaliseur | 0,7696 | 0, 1, 2 | 0, 1, 2 |
| F-z3b | R4 tenue 8 (information) | toutes | produit | 0,5013 | 0 | 0 |
| F-z3b | R4 tenue 8 (information) | toutes | égaliseur | 0,8054 | 0, 1, 2 | 0, 1, 2 |

Programme de la règle de D3 (8) (CALCUL sur REJEU, signal mixte jamais affiché ; pièce k4/verdict_k4.csv) :

| critère | sélection F-r6 | R3 | R1 | robuste | dense | méthode | p / k | D(R3) | D(R1) | seuils de débit | remarque |
|---|---|---|---|---|---|---|---|---|---|---|---|
| D2.8 | toutes | produit | produit | aucun | aucun | — | — | — | — | non | aucun type robuste en R3 et aucun type dense en R1 |
| D2.8 | toutes | produit | egaliseur | aucun | aucun | — | — | — | — | non | aucun type robuste en R3 et aucun type dense en R1 |
| D2.8 | toutes | egaliseur | egaliseur | 1 | aucun | — | — | — | — | non | aucun type dense en R1 |
| D2.8 | sans_incident | produit | produit | aucun | 2 | — | — | — | — | non | aucun type robuste en R3 |
| D2.8 | sans_incident | produit | egaliseur | aucun | 3 | — | — | — | — | non | aucun type robuste en R3 |
| D2.8 | sans_incident | egaliseur | egaliseur | 1 | 3 | proportionnelle | 7/2 | 340,5 | 1 484,7 | oui | t95 NOT RUN |
| D2.8 | sans_incident | egaliseur | egaliseur | 1 | 3 | émulée (décalage 0) | 7/2 | 341,6 | 1 484,0 | oui | t95 NOT RUN |
| D2.8 | sans_incident_cadence_reelle | produit | produit | aucun | 2 | — | — | — | — | non | aucun type robuste en R3 |
| D2.8 | sans_incident_cadence_reelle | produit | egaliseur | aucun | 3 | — | — | — | — | non | aucun type robuste en R3 |
| D2.8 | sans_incident_cadence_reelle | egaliseur | egaliseur | 1 | 3 | proportionnelle | 4/1 | 297,9 | 1 451,0 | oui | t95 NOT RUN |
| D2.8 | sans_incident_cadence_reelle | egaliseur | egaliseur | 1 | 3 | émulée (décalage 0) | 4/1 | 299,4 | 1 450,7 | oui | t95 NOT RUN |
| R/GMI seul | toutes | produit | produit | 0 | 2 | proportionnelle | 3/1 | 261,3 | 1 165,9 | oui | t95 NOT RUN |
| R/GMI seul | toutes | produit | produit | 0 | 2 | émulée (décalage 0) | 3/1 | 261,3 | 1 165,2 | oui | t95 NOT RUN |
| R/GMI seul | toutes | produit | egaliseur | 0 | 3 | proportionnelle | 8/3 | 294,0 | 1 295,1 | oui | t95 NOT RUN |
| R/GMI seul | toutes | produit | egaliseur | 0 | 3 | émulée (décalage 0) | 8/3 | 294,1 | 1 294,1 | oui | t95 NOT RUN |
| R/GMI seul | toutes | egaliseur | egaliseur | 2 | 3 | proportionnelle | 4/1 | 338,7 | 1 540,1 | oui | t95 NOT RUN |
| R/GMI seul | toutes | egaliseur | egaliseur | 2 | 3 | émulée (décalage 0) | 4/1 | 340,4 | 1 539,9 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | produit | produit | 0 | 2 | proportionnelle | 3/1 | 261,3 | 1 165,9 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | produit | produit | 0 | 2 | émulée (décalage 0) | 3/1 | 261,3 | 1 164,6 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | produit | egaliseur | 0 | 3 | proportionnelle | 8/3 | 294,0 | 1 295,1 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | produit | egaliseur | 0 | 3 | émulée (décalage 0) | 8/3 | 294,1 | 1 294,8 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | egaliseur | egaliseur | 2 | 3 | proportionnelle | 4/1 | 338,7 | 1 540,1 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident | egaliseur | egaliseur | 2 | 3 | émulée (décalage 0) | 4/1 | 340,4 | 1 539,9 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | produit | produit | 0 | 2 | proportionnelle | 3/1 | 261,3 | 1 128,4 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | produit | produit | 0 | 2 | émulée (décalage 0) | 3/1 | 261,3 | 1 127,1 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | produit | egaliseur | 0 | 3 | proportionnelle | 3/1 | 261,3 | 1 286,4 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | produit | egaliseur | 0 | 3 | émulée (décalage 0) | 3/1 | 261,3 | 1 284,7 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | egaliseur | egaliseur | 2 | 3 | proportionnelle | 4/1 | 338,7 | 1 490,6 | oui | t95 NOT RUN |
| R/GMI seul | sans_incident_cadence_reelle | egaliseur | egaliseur | 2 | 3 | émulée (décalage 0) | 4/1 | 340,4 | 1 490,4 | oui | t95 NOT RUN |

## T10. Prédictions confrontées, P1 à P20 (pièces indiquées ; NOT RUN avec sa cause)

| n° | prédiction (ADR 0013, D9) | C0 | pièce |
|---|---|---|---|
| P1 | code le plus haut ≤ 1 % en R3 : « aucun » ou « code 0 » | F-t3 produit : code 0 ; F-z3 : code 0 (égaliseur : 2 et 2) | ff1/k1.csv |
| P2 | idem en R2 | NOT RUN (F-m5, F-z5 non filmées) | — |
| P3 | GMI du produit en R3 : 0,203 à 0,537 | F-t3 0,4952 ; F-z3 0,4890 | ff1/captures.csv |
| P4 | 2 px / 4 px par surface en R3 : 0,91 à 1,55 | A-d3 1,995 (GMI 1,956) | labo/k12_surface.csv |
| P5 | FF1 code 3, NET D5 R1 / R3 : 1 601,3 / 0 | R1 1 601,3 (p 3,0628 %, ε 8,19 %) ; R3 produit non publiable (p 100,000 %), égaliseur non publiable (p 8,002 %). Concordance par construction en R1 : NET D5 à ε fixe = brut × 0,998 / 1,10 ; seuls la cadence et le seuil ε ≤ 10 % sont testés | ff1/codes.csv (CALCUL sur REJEU) |
| P6 | D(R1) pour 100 / 250 / 500 en R3, R3 produit, R1 produit : 1 497,3 / 1 341,2 / 1 081,1 (flou 0) | codes 0 + 2 (R / GMI seul) : 1 283,5 / 1 174,1 / 991,8 (-14,3 / -12,5 / -8,3 %) | k4/p6.csv (CALCUL) |
| P6 | D(R1) pour 100 / 250 / 500 en R3, R3 produit, R1 egaliseur : 1 663,5 / 1 471,1 / 1 150,2 (flou 0) | codes 0 + 3 (R / GMI seul) : 1 497,1 / 1 340,9 / 1 080,5 (-10,0 / -8,9 / -6,1 %) | k4/p6.csv (CALCUL) |
| P7, P8, P9 | 8-CH et 8-IR (annexe A, hors critères) | NOT RUN : outils du lot A16 non construits | — |
| P10 à P13 | H2{1,3} | NOT RUN : H2{1,3} non construite (lots A3, A6) ; aucune émission affichée en C0 | — |
| P14 | Haar-D1-E contre H2{1,3} | NOT RUN : ni Haar-D1-E ni H2{1,3} construites | — |
| P15, P15b, P16 | ON-P4, ON-D9, ON-D4 | NOT RUN : variantes non construites | — |
| P17 | (7a), gain de base par groupe | NOT RUN : (7a) non construite, ni filmée (S1, S2) | — |
| P18 | gain de l'égaliseur en R3 : inconnu ; modèle × 1,44 ; 4K × 1,08 à × 1,17 | F-t3 × 1,520 (échantillon égal × 1,521) ; F-z3 × 1,574 (× 1,574) ; F-r6 (4K) × 1,177 (× 1,172) | ff1/captures.csv (CALCUL) |
| P19 | (6) chrominance : aucune prédiction chiffrée | NOT RUN : A-a2 non filmée | — |
| P20 | branche de K4, type robuste code 0 en R3, programme 8 / 3 | voir k4/verdict_k4.txt § 4 (en partie tenue, en partie démentie) | k4/types_admis.csv, k4/verdict_k4.csv |

## T11. Décisions du lot A2

Z-30 (ADR D3 (4)) : bords plus flous si la diaphonie moyenne des 22 zones du pourtour dépasse celle des 18 intérieures (REJEU ff1-edge ; pièce ff1/pourtour_interieur.csv) :

| capture | diaphonie h pourtour / intérieur | diaphonie v pourtour / intérieur | erreur dure pourtour / intérieur | bords plus flous |
|---|---|---|---|---|
| F-r6 | 0,2445 / 0,1861 | 0,2238 / 0,1615 | 0,0879 / 0,0399 | oui |
| F-t3 | 0,4279 / 0,4066 | 0,4135 / 0,3858 | 0,1691 / 0,1505 | oui |
| F-z3 | 0,4326 / 0,4088 | 0,4236 / 0,3789 | 0,1738 / 0,1465 | oui |
| F-z3b | 0,4311 / 0,4068 | 0,4210 / 0,3827 | 0,1686 / 0,1441 | oui |
| F-r6_x2_s0 | 0,4239 / 0,3788 | 0,4096 / 0,3536 | 0,1777 / 0,1393 | oui |
| F-r6_x2_s0.4 | 0,4540 / 0,4101 | 0,4406 / 0,3854 | 0,1916 / 0,1551 | oui |
| F-r6_x2_s0.8 | 0,6645 / 0,6408 | 0,6579 / 0,6228 | 0,2869 / 0,2711 | oui |

G-0 (ADR D10) : un code où R1 perd < 0,1 % ET un mode faible entre 20 et 80 % (CALCUL sur REJEU ; pièce ff1/codes.csv ; R2 NOT RUN) :

| décodeur | code | R1 F-r6 toute la capture % | R1 sans l'incident % (sensibilité) | modes faibles filmés % | condition G-0 (toute la capture) | mode faible entre 20 et 80 % |
|---|---|---|---|---|---|---|
| produit | 0 | 2,412 | 0,000 | F-t3 0,144 ; F-z3 0,011 ; F-z3b 0,000 | non | — |
| produit | 1 | 2,950 | 0,003 | F-t3 99,973 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| produit | 2 | 3,055 | 0,000 | F-t3 100,000 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| produit | 3 | 3,063 | 0,008 | F-t3 100,000 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| produit | 4 | 47,623 | 45,882 | F-t3 100,000 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| produit | 5 | 75,028 | 74,198 | F-t3 100,000 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| produit | 6 | 99,307 | 99,284 | F-t3 100,000 ; F-z3 100,000 ; F-z3b 100,000 | non | — |
| égaliseur | 0 | 2,412 | 0,000 | F-t3 0,000 ; F-z3 0,000 ; F-z3b 0,000 | non | — |
| égaliseur | 1 | 2,650 | 0,000 | F-t3 0,005 ; F-z3 0,000 ; F-z3b 0,003 | non | — |
| égaliseur | 2 | 2,894 | 0,000 | F-t3 0,174 ; F-z3 0,007 ; F-z3b 0,004 | non | — |
| égaliseur | 3 | 3,055 | 0,000 | F-t3 8,002 ; F-z3 1,182 ; F-z3b 0,076 | non | — |
| égaliseur | 4 | 3,055 | 0,000 | F-t3 87,142 ; F-z3 82,823 ; F-z3b 24,415 | non | F-z3b |
| égaliseur | 5 | 3,221 | 0,172 | F-t3 99,234 ; F-z3 99,933 ; F-z3b 94,311 | non | — |
| égaliseur | 6 | 3,750 | 0,719 | F-t3 99,877 ; F-z3 100,000 ; F-z3b 100,000 | non | — |

## T12. Compléments de la relecture

F-t3 (R3, tenue 6), code 3 avec l'égaliseur : pertes par tranches d'états affichés (CALCUL sur REJEU ; pièce k4/pertes_par_etat.csv, colonne egaliseur_c3 ; un état non évalué compte 0 bloc correct) :

| rangs | états | pertes % |
|---|---|---|
| 0 à 99 | 100 | 5,03 |
| 100 à 199 | 100 | 1,00 |
| 200 à 299 | 100 | 3,75 |
| 300 à 399 | 100 | 3,73 |
| 400 à 499 | 100 | 5,97 |
| 500 à 599 | 100 | 25,73 |
| 600 à 620 | 21 | 21,39 |
| 500 à 620 (121 derniers) | 121 | 24,98 |
| toute la rafale | 621 | 8,002 |

F-r6 : états vus seulement sur 3 marqueurs, blocs corrects du produit au code 0 et au code 3 (REJEU en coset ; pièces ff1/incident_F-r6.csv, k4/pertes_par_etat.csv) :

| rang | images | erreur dure de l'état | code 0 | code 3 |
|---|---|---|---|---|
| 0 | 0 | 0,0795 | 58 / 58 | 0 / 59 |
| 1 | 1 | 0,0805 | 58 / 58 | 0 / 59 |
| 223 | 334 | 0,2873 | 0 / 58 | 0 / 59 |
| 224 | 336 | 0,0801 | 58 / 58 | 0 / 59 |
| 225 | 337 | 0,2639 | 0 / 58 | 0 / 59 |
| 226 | 338 339 | 0,2594 | 0 / 58 | 0 / 59 |
| 227 | 340 | 0,3052 | 0 / 58 | 0 / 59 |
| 228 | 341 342 | 0,3240 | 0 / 58 | 0 / 59 |
| 229 | 343 | 0,2931 | 0 / 58 | 0 / 59 |
| 230 | 344 345 | 0,2989 | 0 / 58 | 0 / 59 |
