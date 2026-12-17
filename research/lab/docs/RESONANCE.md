# VORQALUX Optical Lab : lot « résonance », pertes périodiques et blocage de fin de transfert

Date : 2026-12-02. Objet : vérifier, **avant tout mécanisme de réparation**, s'il existe une
résonance entre la cadence de capture, la cadence d'affichage et l'ordonnanceur, à partir des
traces de l'essai physique 2 (profil P0) et d'un modèle temporel exact.

Nature de chaque chiffre :

- **MESURÉ** : lu dans les pièces de l'essai 2 (`research/reports/data/m3_essai2_trace_*.jsonl`,
  `m3_essai2_tx.json`) par une commande citée ;
- **CALCULÉ** : déduit exactement d'un modèle ou d'une énumération (code cité) ;
- **SIMULÉ** : sortie d'une simulation à graines fixes ;
- **SUPPOSÉ** : paramètre physique non mesuré, toujours balayé (temps de réponse de la dalle τ,
  tolérance du démodulateur à une pose mixte α_max, décalage temporel entre rangées de tuiles).

Rien dans ce document n'a été mesuré par le labo lui-même : les seules mesures physiques sont
celles de l'essai 2 (profil P0, récepteur de production). Les campagnes du §6 restent à faire.

## 0. Réponse courte

Hypothèse examinée : « 30 i/s et 20 états/s forment un motif de 100 ms ; avec 20 ms de pose,
≈ 47 % des phases privent un état sur deux de toute pose propre ; la phase dérive lentement ;
si l'ordonnanceur replace le même fragment au même endroit, il est perdu à chaque passage. »

| Point | Verdict | Base |
|---|---|---|
| Motif 3 images / 2 états de détail / 1 état B, période 100 ms | **confirmé** | CALCULÉ |
| « ≈ 47 % des phases sans pose propre » | **réfuté tel quel** : 20,0 % avec transition instantanée (3,33 ms sur une période de phase de 16,67 ms) ; 47 % exigerait E + τ ≈ 24,5 ms, soit τ ≈ 4,5 ms de réponse de dalle | CALCULÉ (τ SUPPOSÉ) |
| « pas de pose propre ⇒ état perdu » | **réfuté** : le démodulateur décode des poses mixtes (α_max > 0 prouvé, valeur non identifiée) | MESURÉ + CALCULÉ |
| Paliers de pertes par voie | **confirmés et expliqués** : paliers à 1/3 exactement sur H, V, D, avec B à 0 % (« détails seuls ») ou à ≈ 2/9 (« toutes voies ») ; dispersion **sous-binomiale** (indice 0,23 à 0,91) : mécanisme déterministe, pas du flou de bougé aléatoire | MESURÉ |
| Ces paliers coûtent-ils des états ? | **aucune perte d'état détectable au-delà de 0,1 %** (borne à 95 %) dans le palier mesurable : 146,84 symboles uniques/s pour un maximum émis de 146,55/s (rendement 100,2 %, qui n'est pas un gain : il est dans la marge) alors que 20 % (B) et 31 à 33 % (H, V, D) des captures échouaient. Borne : écart-type des comptes par ligne σ = 3,5 symboles sur 15 lignes ; la gigue de latence de décodage se télescope sur la fenêtre, d'où rendement ≥ (U − 1,96 σ)/(e·D) = 99,9 % (hypothèse : base de temps de l'émetteur exacte, 119,10 Hz en moyenne). Une perte plus faible n'est pas mesurable avec des traces à une ligne par seconde | MESURÉ + CALCULÉ |
| « La phase dérive lentement » | **non étayé** : les changements de régime sont **abrupts** (1 à 2 s), sans reverrouillage ni trou d'horodatage caméra ; cause candidate : 337 rafraîchissements manqués par l'émetteur (sauts de k·8,33 ms). La dérive d'horloge n'est pas mesurable avec ces traces (cadence caméra 29,996 ± 0,008 i/s) | MESURÉ + CALCULÉ |
| Blocage de fin (70 s sans symbole nouveau) | **pas une résonance** : 75,4 s sans symbole unique alors que le canal était propre (perte par capture médiane B 0,0 %, H 2,9 %, V 0,2 %, D 1,1 %) : aucune voie n'émettait le dernier bloc (carrousel P0), conformément à `research/reports/M4_etude_fragments.md` §4 | MESURÉ |
| « Même fragment au même endroit à chaque tour » (P0, même voie) | **réfuté** pour l'essai : décalage de 3 ou 4 slots (mod 36) par cycle, et un cycle de voie de détail dure 486 s (aucun cycle bouclé pendant l'essai) | CALCULÉ |
| Résonance **entre voies** (P0) | **trouvée** : pour les blocs 4 à 11, la visite D suit la visite H avec un décalage de 1 à 2 slots (mod 36) ; à phase figée défavorable, fin de transfert 427,6 s au lieu de 351,2 s à pertes indépendantes de même taux (+22 %) | CALCULÉ + SIMULÉ |
| Ordonnancement conjoint (défaut de l'émetteur, ADR 0010) | **peu sensible** : +3 % (181,6 s contre 176,3 s) à phase figée ; 185,8 s si la phase saute toutes les 30 s en moyenne | SIMULÉ |

Conséquence : **aucun mécanisme de réparation n'est justifié par la résonance**. Les leviers sont
(1) une pose et des cadences pour lesquelles la phase est **indifférente** (§5.1, §5.2), qui
suppriment les classes de pertes elles-mêmes ; (2) l'ordonnancement entrelacé déjà décidé ; (3) la
mesure directe de la phase par le labo (§6).

## 1. Pièces et commandes

Tout est sous `research/lab/tools/resonance/` (Python, bibliothèque standard uniquement) :

| Fichier | Rôle |
|---|---|
| `common.py` | constantes MESURÉES de l'essai 2, lecture des traces |
| `trace_signature.py` | signature temporelle des pertes, paliers, dispersion, symboles uniques, queue |
| `timing_model.py` | modèle temporel écran → caméra, balayage de phase, cadences sûres, dérive |
| `sched_model.py` | portage Python, en lecture seule, de l'ordre d'émission de `crates/sched` (P0, entrelacé, décalé, conjoint) : le labo ne dépend jamais de `crates/sched` |
| `sched_resonance.py` | répétition des positions d'un tour à l'autre et entre voies ; simulation du temps de fin |
| `test_resonance.py` | 12 tests : modèle temporel (cas analytiques, seuil de tolérance α* confronté au balayage), portage P0 contre l'énumération littérale du DOSSIER §7.1, `current_block` du bilan émetteur de l'essai 2, partition des rangs de l'ordre conjoint, formule fermée du décalage par cycle |

Commandes exécutées (depuis la racine du dépôt) :

```
python -I -m unittest discover -s research/lab/tools/resonance -p "test_*.py"   # 12 tests OK
python -I research/lab/tools/resonance/trace_signature.py   # out/trace_signature.txt, out/trace_series.csv
python -I research/lab/tools/resonance/timing_model.py      # out/timing_model.txt, timing_*.csv
python -I research/lab/tools/resonance/sched_resonance.py   # out/sched_resonance.txt, sched_completion.csv (≈ 60 s)
```

## 2. Modèle temporel exact

### 2.1 Paramètres

| Grandeur | Valeur essai 2 | Nature |
|---|---|---|
| Rafraîchissement | 119,99988 Hz (`refresh_hz_exact`), 119,10 Hz en moyenne effective | MESURÉ |
| Tenue B / détails | 12 / 6 présentations → 100 ms / 50 ms ; transitions B alignées sur une transition de détail sur deux (les deux compteurs partent de n = 0, `crates/sched/src/broadcast.rs`) | MESURÉ (bilan) + code |
| Cadence caméra | 30,011 ± 0,023 i/s (trace 1), 29,996 ± 0,008 i/s (trace 2), sur les plus longues plages à cadence pleine | MESURÉ |
| Pose E | 19,99 ms constante | MESURÉ (`exposure_ns`) |
| Lecture de l'obturateur déroulant | 6,54 ms pour toute l'image 1920×1080 | MESURÉ (valeur rapportée par Camera2, `readout_skew_ns`) |
| Décalage temporel entre rangées de tuiles δ_j | dépend du cadrage, de l'orientation et du balayage de la dalle (≈ 1,9 ms entre rangées si la dalle balaye 2 000 lignes en 8,33 ms) | SUPPOSÉ, balayé de −4 à +3 ms |
| Temps de réponse de la dalle τ | rampe linéaire | SUPPOSÉ, balayé 0 à 6 ms |
| Tolérance à une pose mixte α_max | part maximale de lumière venant d'un autre état pour que l'état majoritaire soit décodé | SUPPOSÉ, balayé 0 à 0,45 |

### 2.2 Équations (`timing_model.py`)

Pour une rangée de tuiles : état n affiché sur [n·T_s + d, (n+1)·T_s + d] avec rampes de durée τ ;
pose k sur [φ + k·T_c + c, φ + k·T_c + c + E]. Seul δ = c − d compte. Le poids w_n de l'état n
dans la pose est l'intégrale exacte des rampes ; l'état majoritaire m est décodé si
α = 1 − w_m ≤ α_max.

Pour T_s/T_c = p/q (fraction irréductible), le motif dure q·T_s = p·T_c et la statistique ne
dépend de φ que modulo **P = T_c/q** (pour l'essai : 100 ms, P = 16,67 ms ; 33,33 ms pour la voie
B). Condition pour que **tout** état ait au moins n poses décodables quelle que soit la phase
(suffisante ; nécessaire et suffisante en strict, α_max = 0, vérifié numériquement par
`test_guaranteed_condition_matches_sweep` sur 48 combinaisons) :

    T_s ≥ n·T_c + τ + E·(1 − 2·α_max)
    ⇔ E_max = (T_s − n·T_c − τ) / (1 − 2·α_max)
    ⇔ f_états,max = 1 / (n/f_caméra + τ + E·(1 − 2·α_max))

### 2.3 Résultats pour l'essai 2 (CALCULÉ, `out/timing_model.txt`)

À 30 i/s et 20 états/s, dans chaque motif de 100 ms un état de détail est vu par **deux** images,
l'autre par **une seule** ; au moins une image sur trois chevauche une transition de détail, à
toute phase, dès que E > 16,7 ms.

| τ (SUPPOSÉ) | phases où un état de détail n'a aucune pose strictement propre | états captés proprement (moyenne sur φ) |
|---:|---:|---:|
| 0 ms | 20,0 % | 90,0 % |
| 2 ms | 32,0 % | 84,0 % |
| 4,5 ms | 47,0 % | 76,5 % |

Avec poses mixtes tolérées : le seuil exact, à τ = 0, est α* = (T_c + E − T_s)/(2E) = 3,32/39,98
= **0,083** (≈ 1/12, et non 1/6) ; dès α_max ≥ α*, **aucun état n'est jamais perdu** (tableau §1.2 de
`out/timing_model.txt` : 0,7 % des phases perdent un état à α_max = 0,080, 0,0 % à 0,084 ;
`timing_model.alpha_threshold`, test `test_alpha_threshold_matches_sweep`). Il découle de la
condition du §2.2 avec n = 1. Avec une rampe de réponse τ, α*(τ) = (T_c + τ + E − T_s)/(2E) est
suffisant (exact à τ = 0, prudent sinon) : 0,133 à τ = 2 ms, 0,196 à τ = 4,5 ms ; 1/6 ne suffit
plus dès τ ≳ 3,3 ms. La pose la plus contaminée (jusqu'à 50 %) est toujours la seconde capture
d'un état déjà vu. Les pertes par
capture d'une rangée sont **quantifiées** : 0 ou 1/3 (test `test_frame_loss_is_quantized`).
À α_max = 0,3, la plage de phases où une image sur trois échoue mesure 8,0 ms sur 16,67 ms.

Signature à trois rangées (§1.3 de la sortie) : avec α_det = 0,30, α_B = 0,40, rangées décalées
de 0/−1/−2 ms (SUPPOSÉ), les phases se répartissent en « calme » (40 %), « détails seuls » (42 % :
B 0 %, détails 22 à 33 %) et « toutes voies » (18 % : **B 22,2 %, détails 33,3 %**), sans aucun
état perdu. Ce dernier régime reproduit au dixième de point le palier mesuré de la trace 2 entre
41,6 et 75,2 s (B 22,0 %, H 33,5 %, V 33,1 %, D 32,5 %). Les paramètres ne sont pas identifiables
avec des traces à 1 ligne/s : c'est une **compatibilité**, pas une mesure.

Poses propres par état (moyenne sur φ, τ = 0, strict) : 30 i/s → 1,35 (E = 5 ms), 1,20 (10 ms),
0,90 (20 ms), pire cas 1, 1, 0 ; 60 i/s → 2,70, 2,40, 1,80, pire cas 2, 2, 1.

### 2.4 Dérive d'horloge et sauts de phase (CALCULÉ)

Une plage défavorable de largeur w dure w/ε et revient toutes les P/ε (ε = écart relatif) :

| ε | plage stricte (w = 3,33 ms) | plage « 1 image sur 3 » à α_max = 0,3 (w = 8 ms) | retour (P = 16,67 ms) |
|---:|---:|---:|---:|
| 10 ppm | 333 s | 800 s | 1 667 s |
| 30 ppm | 111 s | 267 s | 556 s |
| 100 ppm | 33 s | 80 s | 167 s |
| 1 000 ppm | 3,3 s | 8 s | 16,7 s |

Sauts : l'émetteur prolonge l'état affiché quand il manque un rafraîchissement (le compteur `n`
de `Broadcaster::present` est celui des présentations ; `prolonged` = 0 et
`missed_refreshes_est` = 337, `late_presents` = 163 en 374,6 s, MESURÉ). Un saut de k
rafraîchissements décale φ de k·8,33 ms : k impair inverse la phase des détails (± P/2) ; k ≡ 2
(mod 4) échange la frontière « B + détail » et la frontière « détail seul », donc les régimes
« toutes voies » et « détails seuls ». Un déplacement du téléphone qui fait glisser une rangée de
10 % de la hauteur d'image décale sa phase de 0,65 ms (lecture 6,54 ms).

## 3. Confrontation aux traces (MESURÉ, `out/trace_signature.txt`)

Perte par capture = 1 − valides / (18 × images traitées dans la seconde).

| Trace, plage | Régime | B | H | V | D | σ(H) par seconde | Symboles uniques/s |
|---|---|---:|---:|---:|---:|---:|---:|
| T2, 7,1 → 17,2 s (11 s) | toutes voies | 19,9 % | 33,3 % | 32,7 % | 31,6 % | 1,3 pt | 147,7 |
| T2, 41,6 → 75,2 s (34 s) | toutes voies | 22,0 % | 33,5 % | 33,1 % | 32,5 % | 1,5 pt | 22,1 (une seule voie sur un bloc non décodé) |
| T2, 77,2 → 95,5 s (19 s) | calme | 0,0 % | 0,3 % | 0,3 % | 0,3 % | 0,9 pt | 12,6 |
| T2, 102,6 → 107,7 s (6 s) | détails seuls | 0,0 % | 34,6 % | 33,3 % | 33,2 % | 1,6 pt | 20,9 |
| T1, 39,7 → 49,9 s (11 s) | calme | 0,0 % | 1,4 % | 0,7 % | 0,8 % | 0,5 pt | 147,8 |
| T2, 161,5 → 181,9 s (21 s) | calme | 0,0 % | 1,3 % | 0,0 % | 0,2 % | 0,7 pt | 0,0 (queue) |

Ce que ces traces établissent :

1. **Quantification** : les paliers de détail sont à 1/3 (31,3 à 34,6 %), ceux de B à 0 ou ≈ 2/9 ;
   des valeurs de 24-26 % n'apparaissent qu'en entrée de palier (T1, 9,2 s) ou en régime mixte.
2. **Mécanisme déterministe** : indice de dispersion (variance observée / variance binomiale au
   taux du palier) de 0,23 à 0,91 dans les deux paliers « toutes voies » (T2 2,5–17,5 s et
   40–76 s, quatre voies) : les échecs sont **moins** variables que des tirages indépendants,
   signature d'« une image sur trois » ; à l'inverse 12 à 70 sur 96–108 s, plage qui contient un
   épisode de mouvement (99,6–101,6 s, reverrouillage à 99,9 s).
3. **Aucun état perdu dans un palier à 33 %** : T2 2,5–17,5 s, 2 233 symboles uniques en 15,21 s =
   146,84/s pour un maximum émis de 146,55/s à 119,10 Hz (100,2 %). Les quatre voies parcouraient
   des blocs entamés après l'arrêt forcé (B bloc 1 au-delà de sa position à 91,9 s ; H, V, D blocs
   7, 11, 15 entamés à 92 s) : aucun fragment ancien ne gonfle ce compte.
4. **Transitions abruptes** : 75 → 77 s (toutes voies → calme), 95 → 96 s (calme → détails seuls),
   108 → 110 s (détails seuls → calme), chacune en 1 à 2 s, sans événement `lock` (aucun
   reverrouillage entre 37,5 et 99,9 s) et sans trou d'horodatage caméra (`timestamp_gaps` :
   +59 au démarrage de T1, +1 et +71 au démarrage et à la pause de T2, rien d'autre). Une dérive
   d'horloge régulière ferait passer les rangées une à une (paliers intermédiaires à 1/9, 2/9 sur
   plusieurs secondes). Compatible avec des sauts de phase de l'émetteur ; non démontré.
5. **Queue de fin** : 15/16 à t = 159,5 s, 16/16 à 262,4 s ; plus longue plage sans symbole unique
   75,4 s (160,5 → 235,9 s) pendant laquelle 39 secondes sur 75 sont « calmes » et la perte par
   capture médiane vaut B 0,0 %, H 2,9 %, V 0,2 %, D 1,1 % (≈ 35 000 captures valides par voie) :
   le canal fonctionnait, aucune voie n'émettait le bloc manquant.
6. **Pertes propres à H** : en régime calme, H perd régulièrement 1 à 4 % quand V et D sont à
   ≈ 0 % (T1 30–90 s, T2 161–182 s). Les trois voies de détail changent d'état aux mêmes instants :
   une cause temporelle les frapperait également. Cause spatiale probable (flou vertical, voie H
   la plus sensible) : hors du périmètre « résonance », à mesurer par le labo.

Ce que des traces à 1 ligne/s ne permettent **pas** : la phase elle-même, la valeur de α_max et de
τ, l'écart d'horloge (précision ± 270 ppm sur la cadence), l'identification des rangées en échec,
l'attribution des sauts (émetteur ou téléphone). Mesures qui trancheraient : §6.

## 4. Ordonnanceur (`crates/sched`, lecture seule ; `out/sched_resonance.txt`)

La position d'un paquet dans le motif optique se déduit de son slot de voie : état = slot div 18,
tuile = slot mod 18 (18 paquets consécutifs par mise à jour, depuis le slot 0, `broadcast.rs`).
Classe d'une émission : (rangée, parité de l'état) pour H, V, D ; position = slot mod 36 ; rangée
seule pour B (un état B = un motif complet). L'essai 2 utilisait `P0Carousel` (contrôle : le
portage retrouve les `current_block` 6, 0, 4, 8 et `cycles` = 0 du bilan émetteur, test
`test_essai2_current_blocks`).

### 4.1 Même voie, d'un cycle au suivant (CALCULÉ)

Données par cycle P0 : D = C·(K+R)·8 ; Δ = D + ⌊D/15⌋ + [d mod 15 + D mod 15 ≥ 15] (slots
manifeste 1/16). Δ ≡ 0 (mod 36) ⇔ C·(K+R) ≡ 0 (mod 135).

| Fichier | cycle H/V/D | cycle B | Δ mod 36 |
|---|---:|---:|---|
| 4 Mio (C = 16, essai) | 486,2 s | 972,4 s | 3 (27 %), 4 (73 %) |
| 32 Mio (C = 128) | 3 889,7 s | 7 779,4 s | 29, 30 |
| 100 Mio (C = 400) | 12 155,3 s | 24 310,5 s | 21, 22 |
| C = 135, K = 1 025 | 4 102,4 s | 8 204,8 s | **0 (100 %)** : résonance exacte |
| C = 1, K = 108 (K+R = 135) | 3,2 s | 6,4 s | **0 (100 %)** |

Énumération exacte sur 1 500 s (C = 16, K = 1 025) : même position d'un tour à l'autre 0 % pour
toutes les politiques ; même classe 37,8 % (P0, Staggered W = 32 : décalage de 3 ou 4 tuiles),
9,7 à 15,6 % (Joint W = 64, Δ ≡ 30 à 32 : changement de rangée presque toujours) ; à comparer à
1/6 = 16,7 % pour des positions aléatoires.

### 4.2 Entre voies (CALCULÉ)

En P0, le bloc b est visité successivement par plusieurs voies (décalages ⌊lane·C/4⌋). Une visite
de détail émet 10 939,7 slots en moyenne ; huit visites d'écart font 1,87 slot (mod 36). Résultat :
pour les blocs 4 à 11, la visite de D suit celle de H avec δ = 1 ou 2 slots (mod 36) ; les autres
paires de visites consécutives ont δ = 17 ou 18 (parité inversée). **8 paires sur 32** sont
presque alignées : à phase figée, la seconde visite reperd presque les mêmes fragments sources que
la première.

### 4.3 Effet sur le temps de fin (SIMULÉ, C = 16, K = 1 025, récepteur présent à t = 0)

Canaux : `classe1` = rangée 0 des états de détail de parité 1 perdue en permanence (1/6 des
captures de détail : phase figée défavorable) ; `saut1` = même taux, classe retirée au hasard à
des instants exponentiels de moyenne 30 s ; `iid1` = même taux, tirages indépendants par (état,
rangée) ; `classe3`/`iid3` = moitié des états de détail. B jamais touchée. Ordres : réel ;
« résonant » (chaque fragment toujours dans la même classe, pire cas de l'hypothèse) ;
« décorrélé » (décalage aléatoire par visite). Fragments conservés, décodage au K-ième symbole
complet. Fin (s) / queue entre avant-dernier et dernier bloc (s), médiane de 3 graines pour les
cas aléatoires.

| Politique | parfait | classe1 réel | classe1 résonant | classe1 décorrélé | saut1 | iid1 | classe3 réel | iid3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| P0 | 230,9 / 60,8 | **427,6** / 61,0 | 364,6 / 30,4 | 348,5 / 30,6 | 348,2 / 30,4 | 351,2 / 33,4 | 579,4 / 30,4 | 480,6 / 29,8 |
| Staggered W = 32 | 111,1 / 0,0 | 222,0 / 0,0 | 221,9 / 0,1 | 231,0 / 5,2 | 207,6 / 0,4 | 201,5 / 0,5 | 449,7 / 0,1 | 334,5 / 1,9 |
| Joint W = 64 | 111,1 / 0,0 | 181,6 / 0,1 | 189,6 / 0,1 | 200,0 / 5,1 | 185,8 / 0,5 | 176,3 / 0,1 | 339,5 / 0,0 | 321,2 / 3,9 |

Lecture :
- P0 à phase figée : +22 % par rapport à des pertes indépendantes de même taux (427,6 / 351,2 s),
  dû à l'alignement H → D des blocs 4 à 11 (décodés seulement par la visite B) ; dès que la phase
  saute (saut1) la pénalité disparaît (348,2 s).
- L'ordre « résonant » n'est pas le pire : les réparations ont des ESI neufs à chaque visite.
- Staggered : +10 % (classe1) et +34 % (classe3) à phase figée. Joint (défaut actuel) : +3 % et
  +6 % ; c'est l'ordre le moins sensible à la phase.
- Aucun cas ne reproduit la queue de 75 s de l'essai : celle-ci vient de l'ordre P0, pas de la
  phase (§3, point 5).

## 5. Recommandations chiffrées, avant toute réparation complexe

### 5.1 Pose maximale (CALCULÉ ; τ = 2 ms SUPPOSÉ, à mesurer en RZ-1)

E_max pour n poses strictement propres garanties à toute phase (`out/timing_safe_rates.csv`) :

| États/s (tenue à 120 Hz) | 30 i/s, n = 1 | 30 i/s, n = 2 | 60 i/s, n = 1 | 60 i/s, n = 2 |
|---|---:|---:|---:|---:|
| 10 (12) | 64,7 ms | 31,3 ms | 81,3 ms | 64,7 ms |
| 15 (8) | 31,3 ms | - | 48,0 ms | 31,3 ms |
| 20 (6) | **14,7 ms** | - | 31,3 ms | **14,7 ms** |
| 24 (5) | 6,3 ms | - | 23,0 ms | 6,3 ms |
| 30 (4) | - | - | 14,7 ms | - |
| 40 (3) | - | - | 6,3 ms | - |
| 60 (2) | - | - | - | - |

- P0 actuel (B 10/s, détails 20/s) à 30 i/s : **E ≤ 12 ms** (marge 2,7 ms au-delà de τ = 2 ms)
  supprime toute dépendance à la phase ; la pose de 20 ms de l'essai la viole de 5,3 ms.
- Mieux : **60 i/s avec E ≤ 12 ms** garantit deux poses propres par état de détail (robustesse
  au flou ou à une image perdue sans dépendre de la phase).
- Une pose plus courte réduit la lumière : le gain de capteur nécessaire et le bruit résultant
  sont à mesurer (campagne d'échelle de pose du labo) ; rien ici ne le chiffre.

### 5.2 Cadences d'états sûres

f_états,max = 1 / (n/f_caméra + τ + E) en strict. Avec τ = 2 ms, E = 5 ms : n = 1 → 24,8 états/s à
30 i/s, 42,3 à 60 i/s ; n = 2 → 13,6 à 30 i/s, 24,8 à 60 i/s. Tenues entières à 120 Hz
correspondantes : n = 1 → tenue ≥ 5 (24 états/s) à 30 i/s, ≥ 3 (40 états/s) à 60 i/s ; n = 2 →
tenue ≥ 9 à 30 i/s, ≥ 5 à 60 i/s. **Jamais** f_états ≥ f_caméra,
quelle que soit la pose. L'écran à 74,973 Hz donne des rapports non rationnels avec 30/60 i/s : la
phase balaye d'elle-même, les pertes sont moyennées (pas de palier long) mais aucune garantie ne
tient sans la condition ci-dessus.

### 5.3 Règles d'ordonnancement

1. La règle §5.1 d'abord : si toute phase est sûre, les classes de pertes n'existent plus et
   l'ordonnancement n'a rien à compenser.
2. Garder l'ordre conjoint (ADR 0010) : seul ordre peu sensible à une phase figée (+3 %).
3. Pour tout nouvel ordre ou profil : deux émissions successives d'un même rang de bloc (toutes
   voies confondues) doivent changer de classe. Pour le motif 3:2 et 6 tuiles par rangée, un
   décalage par tour Δ ≡ ±6 (mod 36) parcourt les six classes (rangée, parité) en six tours ;
   proscrire |Δ mod 36| ≤ 2 et Δ ≡ 0. Généralisation : Δ ≡ ±(tuiles par rangée) modulo
   (tuiles × états par motif), avec un pgcd qui laisse toutes les classes accessibles.
4. P0 reste la référence normative : ne pas le modifier ; éviter seulement de comparer des
   profils sur un fichier tel que C·(K+R) ≡ 0 (mod 135) sans le signaler (résonance exacte).
5. Ne pas répartir les fragments d'un même symbole sur des rangées différentes à l'intérieur d'un
   état (permutation des tuiles) : une rangée perdue toucherait alors davantage de symboles.

### 5.4 Émetteur

Garder la prolongation d'état sur rafraîchissement manqué (un état n'est jamais raccourci : la
garantie §5.1 tient) ; réduire et **journaliser** les rafraîchissements manqués (horodatage QPC
de chaque présentation, statistiques DXGI) pour attribuer les sauts de phase. Les 337
rafraîchissements manqués de l'essai ont eu lieu avec des compilations en parallèle.

## 6. Campagnes du labo qui vérifieront chaque point

Toutes utilisent le contrat « jeu de captures » (`frames.jsonl` : `sensor_timestamp_ns`,
`exposure_ns`, `rolling_shutter_skew_ns`, `frame_duration_ns`) et des états pseudo-aléatoires dont
l'indice est lisible **dans** l'image, par rangée de tuiles. Instrument clé du décodeur du labo :
pour chaque image et chaque rangée, estimer par moindres carrés la contamination
α = part de l'état n+1 dans la pose, à partir des vérités terrain des états n et n+1 (aucun
échange avec l'émetteur). Le journal horodaté de l'émetteur reste un banc de mesure.

| Campagne | Conditions | Mesure | Critère |
|---|---|---|---|
| RZ-1 balayage de phase | `campaigns/rz1_balayage_phase_h6.json` et `_h12.json` (écran A, 120 Hz, tenues 6 et 12 : échelon temporel, P0 2 px, binaire 4 px, 8,5 s chacun) ; caméra MANUAL_SENSOR, `frame_duration_ns=33400000` (extra de l'application de capture, CAPTURE_ANDROID.md) au lieu de 33,333 ms (glissement 0,067 ms/image : P = 16,67 ms balayée en 250 images, 8,3 s) ; E ∈ {2, 5, 10, 15, 20, 25} ms, gain compensé ; ≥ 3 tours par point | pertes par capture et états captés en fonction de φ, par rangée ; α par image | carte mesurée contre `out/timing_phase_map.csv` : part de phases à état perdu à ± 5 points, E_max à ± 1 ms ; en déduire τ et α_max |
| RZ-2 cadences | 30 et 60 i/s × tenues {2, 3, 4, 5, 6, 8, 12} à 120 Hz × E ∈ {2, 5, 10} ms | part des états vus ≥ 1 et ≥ 2 fois | vérifier f_états,max (§5.2) ; points hors formule = nouvelle cause à expliquer |
| RZ-3 dérive et sauts | 15 min à configuration fixe, machine au repos puis chargée (compilation) ; journal QPC de l'émetteur | indice d'état décodé contre `sensor_timestamp_ns` → période d'affichage dans l'horloge du téléphone (ppm, ajustement linéaire), sauts de phase datés ; rapprochement avec les présentations en retard | ppm à ± 1 ; chaque saut attribué (émetteur, téléphone, mouvement) |
| RZ-4 rangées | portrait, paysage gauche, paysage droit ; deux distances | δ_j entre rangées et entre colonnes à partir des cartes de α | comparer à 6,54 ms × hauteur relative et au balayage de la dalle |
| RZ-5 écran 74,973 Hz | tenues 3 à 6, 30 et 60 i/s | pertes moyennes, absence de paliers longs | pertes moyennes contre §2 (balayage) à ± 5 points |
| RZ-6 rejeu ordonnanceur | masques de pertes (image, rangée) mesurés en RZ-1/RZ-3 rejoués dans `sched_model.py` (P0, Staggered, Joint) | temps de fin, queue | écart au modèle `classe`/`saut` ; décision sur §5.3 |
| RZ-7 voie H | régime calme, téléphone sur pied puis tenu | pertes par voie et par rangée | confirmer ou écarter la cause spatiale de l'excès de pertes H (§3, point 6) |

## 7. Limites et problèmes ouverts

- τ, α_max et δ_j sont supposés ; la compatibilité du §2.3 ne les identifie pas.
- Les traces n'ont pas de compteurs par tuile ni par image (le code de télémétrie actuel en a,
  `TileCapture`, mais pas les traces de l'essai 2) : la quantification par rangée n'est vue
  qu'à travers des moyennes par seconde.
- Attribution des sauts de phase non démontrée (émetteur probable, mouvement possible).
- La simulation du §4.3 conserve tous les fragments (le récepteur réel ne persiste que les
  fragments sources, ADR 0007) et ne modélise ni le manifeste ni l'arrivée tardive du récepteur.
- R1sAffinePolicy n'est pas portée (elle ne change que l'ordre des blocs par tour).
- Les recommandations de pose ignorent le bruit : une pose de 12 ms (ou de 5 ms) peut dégrader le
  SNR ; c'est la campagne d'échelle de pose du labo qui tranchera.
