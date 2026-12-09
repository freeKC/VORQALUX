# Capteur principal seul, à deux, à trois : analyse des traces du 2026-12-09 (S24PLUS-A)

Sources : `phone/<horodatage>/dec-*/` (trace_natif.jsonl, trace.jsonl, resume.txt, top_mi_parcours.txt).
Outils : `analyse_traces.py` (CSV par seconde et par source, `resume_essais.csv`, `fenetres.csv`,
`resume.txt`), `vue_lisible.py` (`per_seconde_lisible.txt`), `fenetres_choisies.py` (`fenetres_choisies.csv`).
Limites, dites une fois pour toutes : une prise par configuration, ordre fixe, téléphone tenu à la
main, aucune répétition ; aucune comparaison ci-dessous n'a de barre d'erreur. « Principal » = s1 = capteur physique 5 (5,4 mm) ; s0 = ultra grand-angle (2,2 mm), s2 = téléobjectif (7,0 mm).

## 1. Le constat d'ensemble vient surtout de secondes sans l'écran dans le champ

MESURE. Dans dec-trio-12m, de 4 s à 29 s, AUCUNE image avec bandeau sur aucune des trois sources
(750 images par source traitées, 0 bandeau) ; luminance moyenne du principal 12 à 31 (contre 120 à
145 quand il décode). À 30 s, la luminance saute dans la même seconde sur les trois capteurs (s0
41 vers 58, s1 35 vers 104, s2 20 vers 146) et le décodage démarre ; attache du manifeste à 29,3 s.
MESURE. Dans dec-s0s1-12m, le principal ne voit aucun bandeau de 2 s à 47 s puis de 53 s à 56 s
(luminance 42 à 93) ; à 58 s sa luminance passe de 92 à 140 et il décode jusqu'à la fin. Attache à 41,5 s.
MESURE. Les moyennes « 9 états/s » (trio) et « 5 états/s » (duo) divisent donc par 75 s une
activité qui n'a duré qu'environ 48 s (trio) et 17 s (duo).
HYPOTHÈSE. Le saut simultané, d'amplitude croissante avec la focale (x1,4, x3, x7), est celui d'un
changement de scène (visée, ou écran qui ne montrait pas le signal), pas d'un réglage d'un capteur :
une pose réellement changée ferait varier les trois luminances dans le même rapport.

## 2. Principal, fenêtres où l'écran est dans le champ (`fenetres_choisies.csv`)

| configuration (fenêtre)       | bandeau/s | états/s | jamais vus/s | blocs déc./s | blocs déc./état | montrés/état | perte non conv. | plafonnés | luma |
|-------------------------------|-----------|---------|--------------|--------------|-----------------|--------------|-----------------|-----------|------|
| seul, s1-12m (1 à 33 s)       | 27,9      | 18,2    | 0,55         | 310          | 17,1            | 29,5         | 0,44            | 9 %       | 142  |
| à deux, s0s1 (59 à 76 s)      | 30,1      | 19,1    | 1,65 (*)     | 526          | 27,6            | 29,2         | 0,07            | 3 %       | 149  |
| à trois, trio A (30 à 56 s)   | 29,8      | 14,3    | 5,27         | 99           | 6,9             | 19,4         | 0,66            | 11 %      | 129  |
| à trois, trio B (63 à 78 s)   | 29,7      | 15,4    | 4,00         | 250          | 16,2            | 23,2         | 0,34            | 17 %      | 138  |
| natif 4K, une caméra (2 à 22 s)| 28,6     | 17,6    | 1,40         | 458          | 26,0            | 30,2         | 0,15            | 4 %       | 140  |

(*) dont 16 états comptés d'un coup à 60 s, au retour de la visée (voir § 4, anomalie A1).
MESURE. À deux, le principal visé fait AUSSI BIEN OU MIEUX que seul (19,1 contre 18,2 états/s,
526 contre 310 blocs/s). L'essai à deux n'a pas été reconstruit faute de temps visé (10,5 Mio prouvés
sur 12 avec environ 18 s utiles), pas par un débit plus faible.
MESURE. À trois, même visé et avec un bandeau sur presque chaque image (99,7 %), le principal perd
environ 4 à 5 états/s « jamais vus », montre moins de blocs par état (19 à 23 contre 29) et décode
moins de blocs par état, très inégalement entre deux moments du même essai (6,9 puis 16,2).
MESURE. Petits fichiers (6 à 7 s visées) : trio-a s1 11,6 états/s, 11,7 blocs/état ; s1-b seul
11,3 états/s, 11,8 blocs/état : aucune différence à trois sur cet essai court.

## 3. Hypothèses

**H1 charge, ordonnancement.** MESURE : à trois, CPU du processus 5,0 à 5,6 cœurs (seul 2,4, à deux
4,0) ; top à mi-parcours 321 % puis 260 % d'inactivité sur 1 000 % ; front p95 global 95 à 115 ms
(seul 81 à 97) ; ldpc_wait p95 global 183 ms. MAIS les pertes que le pipeline COMPTE pour le principal
sont faibles et pas plus fortes à trois : fenêtre trio A, 7 images évincées, 0 refus, 18 états
abandonnés avant LDPC, contre 137 états jamais vus ; seul, 21 évincées, 10 refus, 18 abandons sur 33 s.
Plafonnement LDPC : 17 % des états dans trio B qui décode pourtant 16,2 blocs/état, comme la seconde
moitié de l'essai seul (19 %, 19,6 blocs/état). Toutes les images soumises sont traitées.
Exclu par ces données : que l'écart à trois vienne d'images jetées, d'états abandonnés ou du
plafonnement LDPC tels qu'ils sont comptés. Non exclu : un coût qui ne passe par aucun compteur
(voir A2), ni un effet de la charge sur le fil d'ingestion.
MESURE, effet réel de la charge : le pipeline du téléobjectif, qui n'a jamais vu de bandeau, a
consommé en moyenne 0,86 fil occupé et évincé 246 images ; il progresse par à-coups (0 image traitée
pendant 1 à 4 s, puis 76 à 186 d'un coup ; un fil de front à 100 %, l'autre à 0 %). Le principal a
eu un tel gel une fois (57 à 59 s : 0 image traitée, puis 61 ; 9 évictions ; 48 jamais vus à 60 s),
au moment où sa luminance baissait (131 vers 78) : visée partielle.

**H2 chauffe, bridage.** MESURE : trio thermique 0 jusqu'à 41 s, 1 de 42 à 71 s, 2 ensuite ; trio
A (thermique 0 à 1) est PIRE que trio B (1 à 2). Le duo et le natif 4K ont tourné entièrement en
thermique 2 et sont les meilleurs. Fréquences moyennes des cœurs 4 à 8 : 1,5 à 1,8 GHz dans tous les
essais. Exclu pour ces prises : la chauffe comme cause principale. Non mesuré : température du capteur.

**H3 images différentes à plusieurs flux.** MESURE : pose 8 ms, ISO 110, cadence 29,3 i/s, période
33,33 ms, écart max 33,36 ms, identiques seul et à trois ; mais ces valeurs viennent du résultat
PRÉCÉDENT (métadonnées exactes 10 sur 2 255) ; le skew rapporté pour s1 vaut 6 540 750 ns dans TOUS
les essais, 4K natif compris : valeur fixe, pas une mesure. Netteté, mode capteur, instant réel de
pose : non mesurés. Ce que montrent les données : à trois, des états manquent ou sont vus en partie
alors que chaque image a un bandeau et qu'aucune n'est jetée ; cela relève du MOMENT où les images
sont prises par rapport aux états de l'écran (30 i/s pour 20 états/s, pose + lecture + balayage
de l'écran contre 16,7 ms de marge) ou de ce que l'image contient, pas du calcul.
Indécidable avec une prise : un mode capteur différent à trois flux, ou simplement une phase
caméra / écran défavorable tirée au hasard dans cette prise (la phase n'est pas tracée).

**H4 cadrage à la main.** MESURE : cause dominante des chiffres sur 75 s (§ 1). Sur les fenêtres
visées, blocs décodés par état et luminance du principal sont rangés dans le même ordre (149 : 27,6 ;
142 : 17,1 ; 138 : 16,2 ; 129 : 6,9). HYPOTHÈSE : luminance = part de l'écran dans le champ, donc
distance et taille du module en pixels ; quatre points, une prise : une corrélation, pas une preuve.

**H5 chemin multi-sources.** MESURE : pertes caméra comptées 0 dans tous les essais (numérotation
par horodatage : aucune perte inventée) ; refus « source inconnue » 0 ; contradictions 0. Horodatages :
les images de s0 et s2 portent l'horodatage LOGIQUE (écart s0 − s1 et s2 − s1 exactement 0,0 µs)
alors que leur SENSOR_TIMESTAMP physique précède de 30,9 ms (s0, dispersion 15 ms, de 17 à 50 ms) et
19,0 ms (s2). Sans effet sur le principal (son horodatage est le logique) ni sur la fusion (par
étiquette et compteur) ; faux pour s0 et s2 d'environ une image. Exclu : H5 comme cause du déficit du
principal, pour les mécanismes tracés.

## 4. Anomalies de mesure

A1. `states_never_seen` compte les trous de compteur entre états clos, y compris pendant les secondes
où l'écran n'était pas visé : 220 d'un coup à 42 s (s0, duo), 112 à 48 s, 105 à 58 s (s1). Le verdict
« temps réel NON TENU : 661 jamais vus » du trio mélange visée et pertes de temps réel ; il ne mesure
pas le temps réel.
A2. Les gels du pipeline (0 image traitée pendant 1 à 4 s) n'apparaissent dans aucune latence
(front max 212 ms, démodulation max 196 ms) : la finalisation et l'attente du verrou du front ne
sont pas chronométrées ; les fils n'ajoutent leur occupation qu'en fin d'itération (valeurs > 1,0).
A3. Les latences (`latency_ms`) ne sont que globales, pas par source.
A4. `type_skipped` / `type_excluded` (politique de saut par type) existent dans le pipeline mais ne
sont pas exportés : « montrés/état » plus bas à trois ne peut pas être imputé au saut de types.
Aucun compte de blocs par type dans les traces.
A5. `top_mi_parcours.txt` trie par PID et coupe à 20 lignes : le processus HAL caméra n'y figure pas.
A6. Pose, ISO, skew : valeurs du résultat précédent (exactes 0 à 10 sur 2 255) ; `numero_image_camera2`
est le dernier numéro connu (811 quand 1 115 images étaient soumises), donc périmé.
A7. dec-s1-a (15 h 21, hors liste) n'a jamais vu l'écran (luminance 7 à 45, 0,6 % d'images avec bandeau).

## 5. Ce qu'il faut changer ou mesurer ensuite, par rendement attendu

1. Protocole : ne démarrer le chronomètre (ou ne juger) qu'après N secondes de bandeau sur le
   principal ; rapporter débit et états/s sur le temps visé ; refaire seul / duo / trio en ordre
   alterné (ABCCBA), 3 répétitions chacun, téléphone posé si possible (6 prises de 40 s par config).
2. Mettre en veille le pipeline d'une source sans bandeau depuis 2 s (1 image analysée sur 10),
   et corriger les gels du front sur images sans bandeau exploitable (A2) : gain direct à trois.
3. Séparer `states_never_seen` en « pendant une absence de bandeau » et « entre deux états vus » (A1).
4. Enregistrer les plans Y du principal à trois flux puis REJOUER hors ligne : même déficit sans
   contrainte de calcul = H3 ou phase ; déficit disparu = H1. C'est le test qui tranche.
5. Tracer par image l'horodatage capteur et l'état de l'écran vu (compteur), pour mesurer la phase
   caméra / écran et la couverture des états ; exporter les sauts par type et les latences par source.
6. Corriger l'horodatage de s0 et s2 (SENSOR_TIMESTAMP physique) et tracer le HAL dans `top`.
