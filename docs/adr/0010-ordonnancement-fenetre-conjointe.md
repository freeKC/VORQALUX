# ADR 0010 : Ordonnancement par défaut de l'émetteur, fenêtre conjointe des quatre voies

Date : 2026-12-02 ; Statut : accepté. Remplace, pour l'émetteur `vorqalux-tx` seulement, le
choix « P0Carousel par défaut » du point 1 de l'ADR 0005 ; le carrousel P0 strict reste
implémenté, sélectionnable et testé.

## Contexte

Essai physique 2 (`research/reports/M3_physique_essai2.md`, 4 Mio, C = 16) : le dernier chunk a
attendu de 15/16 (93,75 %) à la fin pendant 100 s, dont 70 s sans un seul symbole nouveau. Avec
le carrousel P0 (DOSSIER §7.1), chaque voie visite les blocs l'un après l'autre (K sources puis
R réparations) et un bloc manqué ne repasse qu'à la visite suivante d'une voie. Deux causes,
mesurées en simulation logique (rapport `research/reports/M4_ordonnancement.md`) :

1. **Doublons entre voies.** Les sources (ESI < K) sont communes aux voies. Les quatre voies
   partent à floor(lane·C/4) mais H, V, D vont deux fois plus vite que B : elles rattrapent les
   blocs déjà couverts par une autre voie. Sans aucune perte, un récepteur qui voit les quatre
   voies finit en ≈ 2,3 × le minimum C·K / 157,5 symboles/s, quel que soit C.
2. **Revisite proportionnelle à C.** Un bloc incomplet attend la visite suivante d'une voie ;
   la queue 15/16 → fin vaut ≈ 1/4 du temps total (58 s pour C = 16, 15 567 s pour C = 4096, à
   1 % de pertes par paquet, simulation).

Le format V1 permet tout autre ordre : chaque paquet porte bloc, ESI et fragment, vq-rx ingère
dans n'importe quel ordre. Aucune négociation n'est nécessaire.

## Décision

Ordonnancement par défaut de l'émetteur : **`JointPolicy` avec W = 64**
(`PolicyChoice::Joint { window: 64 }`, nom `joint:64`, `crates/sched/src/policy.rs`).

- Les quatre voies parcourent les MÊMES fenêtres de W blocs consécutifs (bloc i en position i,
  dernière fenêtre partielle), entrelacées : rang t pour les w blocs, puis t+1, etc.
- Les K+R rangs d'un bloc sont découpés en 7 unités de n_B = ceil((K+R)/7) rangs (le débord,
  au plus 6 rangs, revient au début). Au tour r (un tour = un passage sur les C blocs), B émet
  l'unité r mod 7, H les unités r+1 et r+2, V r+3 et r+4, D r+5 et r+6 (mod 7). Les cadences
  P0 étant 1:2:2:2, les quatre voies quittent une fenêtre ensemble (vérifié par test, à quelques
  slots près au changement de fenêtre). Cela exige des tenues EXACTEMENT au rapport 2 : hors
  P0, l'émetteur impose tenue B = 2 × tenue des détails (`Cadence::for_schedule` ; à 165 Hz
  16 / 8 au lieu de 17 / 8). Sans cela, à 165, 90 ou 50 Hz, les voies dérivent sur des
  fenêtres différentes et l'émetteur reconstruit 2278 à 2523 encodeurs en 10 min simulées au
  lieu de 64 à 128 (rapport M4 § 4.5).
- Rang s → ESI comme en P0 : s < K source s ; sinon réparation K + (4e + lane)·R + (s − K),
  avec **e = r** (ramené dans le domaine d'ESI de la voie) : réparations fraîches à chaque tour.
- Inchangés : slot manifeste 1/16 par voie (fragment floor(slot/16) mod 8), 8 fragments
  consécutifs par symbole, format des paquets, identité (bloc, ESI) des symboles.

Propriétés (tests `crates/sched/tests/joint.rs`) : à chaque tour, les tranches des quatre voies
forment une partition des K+R rangs de chaque bloc (un récepteur qui voit tout reçoit K+R
symboles distincts par bloc pendant le seul passage de la fenêtre) ; chaque voie SEULE couvre
toutes les sources de tous les blocs en au plus 7 tours (6 pour H, V, D), donc la voie B seule
couvre tout le fichier et un récepteur arrivant à n'importe quel moment finit par tout recevoir ;
état sérialisé (même format `VQSCHED1`, code de politique 5) et reprise exacte ; ordre recalculé
indépendamment dans le test.

Ressources. Émetteur : W + 4 = 68 encodeurs en cache, indépendamment de C. Borne
`MAX_JOINT_WINDOW` = 64 : c'est la taille de l'index des fragments du récepteur vq-rx 0.1.0
(`tracked_blocks` / 4 = 64) ; au-delà, les relectures d'index explosent (C = 400, 1 % :
139 300 pour W = 128 contre 400 pour W = 64, simulation). Récepteur : **environ W blocs
ouverts SEULEMENT si chaque bloc aboutit pendant le passage de sa fenêtre** (pertes faibles,
aucune absence), sous les LRU par défaut de vq-rx (`tracked_blocks` = 256, index des
fragments = 64), donc aucune modification de vq-rx et compatibilité avec le récepteur 0.1.0
déjà installé. Dès qu'un passage ne suffit pas (absence, pertes fortes, voie B seule), les
blocs incomplets restent ouverts jusqu'au tour suivant : O(C) blocs ouverts et un disque
temporaire de l'ordre de S, **plus qu'avec P0** en voie B seule (C = 128 : 128 blocs / 36,0 Mio
contre 1 / 0,3 Mio ; chaque bloc reste ouvert 7 tours) et avec des absences (C = 4096, aveugle
30 s toutes les 3 min : 4096 blocs / 1103,6 Mio contre 1103 / 687,2 Mio à une graine,
1111 / 800,1 Mio au pire de 4 graines). Le budget disque de vq-rx (taille + 1,5·S + 64 Mio)
est réservé dès l'acceptation du manifeste : pas de refus nouveau. Écritures de fragments :
58 458 contre 4026 pour P0 (`vorqalux logical`, 32 Mio, 1 %, graine 1, simulation logique),
soit ≈ 14,5 fois plus ; effet sur l'usure flash du téléphone : NOT RUN. Garder P0 quand
l'émetteur ne diffuse que B a été envisagé (moins de ressources, mais 7771 s contre 7350 s à
C = 128) : non tranché, l'interface laisse le choix du carrousel P0 strict.

Sélection : `vorqalux-tx send|selftest --schedule joint[:W]|p0|…` (défaut `joint:64`), choix
« Ordonnancement » dans l'interface (fenêtre conjointe par défaut, carrousel P0 strict),
appliqué au démarrage par `TxSession::set_policy` sans repréparer le fichier. Les commandes de
laboratoire `vorqalux logical|sim|export-frames` reçoivent `--schedule` mais gardent `p0` par
défaut pour que les commandes exactes des rapports M2/T08/T09 restent reproductibles.

## Alternatives chiffrées (simulation logique au niveau paquet, rapport médian au minimum C·K)

| C (taille) | scénario | P0 | R1-S | fenêtres P0 W=32 | entrelacement total | départs pondérés seuls | fenêtres décalées + rangs tournés W=32 | **conjointe W=64** | entrelacement total + rangs tournés (non borné) |
|---|---|---|---|---|---|---|---|---|---|
| 16 (4 Mio) | 1 % | 2,23 | 3,17 | 3,73 | 3,73 | 1,42 | 1,17 | **1,18** | 1,17 |
| 16 | trace essai 2 | 4,10 | 4,48 | 4,00 | 4,00 | 4,17 | 2,60 | **2,53** | 2,60 |
| 400 (100 Mio) | 1 % | 2,33 | 3,76 | 2,55 | 3,73 | 1,34 | 1,45 | **1,33** | 1,19 |
| 400 | 5 % | 3,49 | 4,60 | 3,54 | 3,74 | 3,33 | 3,09 | **2,64** | 1,97 |
| 400 | aveugle 30 s / 3 min | 4,62 | 6,11 | 3,45 | 3,88 | 3,97 | 3,03 | **2,64** | 1,68 |
| 4096 (1 Gio) | 1 % | 2,33 | 4,29 | 2,32 | 3,73 | 1,33 | 1,38 | **1,34** | 1,19 |
| 4096 | aveugle 30 s / 3 min | 9,33 | 6,73 | 3,48 | 3,75 | 3,33 | 3,32 | **2,66** | 1,76 |
| 4096 | arrivée tardive | 2,33 | 4,81 | 2,33 | 2,15 | 2,00 | 2,00 | **1,34** | 1,38 |

Tableaux complets, p95, pires cas, queues 15/16 → fin et ressources : rapport M4.

Rejetées :
- **P0 strict** comme défaut : doublons entre voies et queue proportionnelle à C (ci-dessus).
- **R1-S affine** : une permutation différente par tour casse la régularité des revisites ;
  plus lent que P0 dans tous les cas simulés.
- **Entrelacement par fenêtres ou total avec l'ordre des rangs du P0** : quand plusieurs voies
  couvrent les mêmes blocs en même temps, elles émettent les mêmes sources dans le même ordre
  (3,73 sans perte pour C ≤ W). L'entrelacement seul ne corrige donc pas le problème.
- **Entrelacement total avec rangs tournés** (`fullrot`) : meilleur temps simulé (1,19 à 1 %,
  1,97 à 5 % pour C = 400) mais tous les blocs restent ouverts jusqu'à la fin : pour C = 400,
  49 648 relectures de segments (`block_loads`) et 339 116 relectures d'index de fragments
  (médianes) avec les LRU de vq-rx, 1,1 Gio de données temporaires pour C = 4096 ; côté
  émetteur, un encodeur par bloc. Incompatible avec « ressources bornées quelle que soit la
  taille » sans refondre vq-rx.
- **Fenêtres décalées par voie (`StaggeredPolicy`, gardée comme ablation)** : chaque fenêtre
  n'est servie que par une voie par tour ; 4·W blocs ouverts ; plus lent que la fenêtre
  conjointe sous pertes (C = 400, 5 % : 3,09 contre 2,64).
- **Fenêtre conjointe W = 32 ou 128** : identique à W = 64 pour C ≥ 400 ; W = 128 meilleur pour
  C ≤ 128 (fichier entier entrelacé) mais 128 blocs ouverts dépassent l'index de fragments de
  vq-rx (64) : 46 383 relectures d'index (médiane, C = 128, 1 %) ; W = 32 plus lent sur la trace
  (C = 4096 : 4,00 contre 2,67). L'émetteur refuse donc W > 64 (`MAX_JOINT_WINDOW`).
- **Redondance accrue par passage** (K + R' rangs par tour, R' de 1,25 R à 3 R) : voir
  « Limites » ; aucune valeur ne domine sous l'ensemble des scénarios.

## Écarts assumés au DOSSIER §7.1

L'ordonnancement par défaut n'est plus le carrousel P0 normatif : ni offsets floor(lane·C/4),
ni « K sources puis R réparations » par visite, ni époque = cycle de voie (époque = tour de
fenêtre conjointe). Le wire V1, le manifeste, les ESI (même formule, même domaine 24 bits, même
bouclage sûr), le slot manifeste 1/16 et la couverture intégrale par chaque voie sont conservés.
Le récepteur n'en dépend pas. Le profil P0 conforme reste disponible (`--schedule p0`,
`PolicyChoice::P0Carousel`) et couvert par les tests `p0_order`, `coverage`, `end_to_end`
(matrice exécutée pour P0 ET pour le défaut) et `broadcast`. `TxConfig::default()` et
`PolicyChoice::default()` (émetteur) donnent la fenêtre conjointe ; `TxSession::open_default`
reste au carrousel P0 de référence, car des outils et tests existants (`apps/cli/tests/t14`,
`crates/ffi/tests`) supposent l'ordre exact du DOSSIER §7.1.

## Limites

**Attente finale (la plainte de l'essai 2, après 93,75 %).** Elle n'est réduite que si un
seul passage suffit à chaque bloc de la dernière fenêtre : sur la trace de l'essai 2, C = 16,
queue 15/16 → fin 1 s médiane / 5 s p95 contre 26 / 66 s avec P0. Sinon la fin attend le tour
suivant entier, ≈ C × 8,72 s à cadence normale (≈ 58 min pour 100 Mio, ≈ 9,9 h pour 1 Gio) :
sur la trace à C = 400, queue 180 s médiane mais **3613 s au p95, pire que P0 (3272 s)**, durée
totale bimodale (rapport 2,67 médian, 3,98 au p95 = pire cas, un troisième tour), qui reste
inférieure à celle de P0 (5,74 / 5,83). Une redondance accrue par passage (K + 1,25 R à
K + 3 R par tour, variante de laboratoire `JointPolicy::with_pass_repairs`) a été évaluée
(rapport M4 § 4.4) : aucune valeur ne domine (2 R supprime la bimodalité à C = 400 sur la
trace, 3,18 / 3,20, mais ralentit la médiane et tous les cas à pertes faibles ; C = 4096 :
1,34 → 1,59 à 1 %) ; l'émetteur, aveugle, ne peut pas l'adapter aux pertes du moment. R' = R
reste le défaut.

Résultats de simulation logique (modèle de pertes par paquet, décodage RaptorQ modélisé par
K + h symboles avec P(h ≥ j) = 0,01^j), recoupés par le pipeline complet RaptorQ + vq-rx de `vorqalux logical` (simulation logique)
(RaptorQ, vq-rx) pour C = 16, 128 et 400 : mêmes rapports à 0,01 près. Aucun essai physique
avec ce nouvel ordre : NOT RUN. Sous fortes pertes (≥ 5 % par paquet, soit ≥ 34 % de symboles
perdus), un passage ne suffit pas et la fin attend toujours le tour suivant de la fenêtre :
rapport ≈ 2,65 pour tout C ≥ 400 (au lieu de 3,5 avec P0). La suppression de ce plancher demande
soit une réparation inter-blocs (DOSSIER §7.2 R&D P4, R2), soit un récepteur capable de garder
tous les blocs ouverts (entrelacement total), soit de fiabiliser le fragment (V2 bulk).
