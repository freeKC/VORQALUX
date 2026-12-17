# VORQALUX — Spécification R&D 0.2
**2 décembre 2026 | Extension du protocole de référence 0.1 | écran → caméra uniquement**

## 1. Contrat et ordre de priorité

Le dossier DOSSIER.md contient le format de référence P0/Wire V1 et la proposition P1/Wire V2, les applications et leurs contraintes. Le présent document complète ce dossier et prime sur lui pour la feuille de route et les objectifs scientifiques. Le numéro 0.2 du dossier n'est PAS une nouvelle version du format binaire de base. Ne pas modifier les fixtures v1. Les profils R1–R4 ci-dessous sont expérimentaux, activables explicitement, et ne doivent pas empêcher le chemin P0 de fonctionner. Ne pas exiger une implémentation simultanée de tous les axes avant un premier fichier réel.

| Exigence produit | Décision ferme |
|---|---|
| Canal | Strictement écran → caméra, même pour découverte, contrôle, adaptation et reprise. Aucun retour, même manuel ou facultatif. |
| App TX | Windows PC portable, drop fichier, préparation en streaming, plein écran, émission infinie jusqu'à arrêt local. |
| App RX | Android natif, caméra arrière, recherche/cadrage, contrôle réel des capacités, progression, chunks, débit et reprise. |
| Compatibilité | Même diffusion, récepteurs hétérogènes simultanés ; chaque voie de base couvre l'objet entier. |
| Données | Tout fichier, taille 64 bits, 1/10/100 Gio à qualifier progressivement ; pas de compression obligatoire. |
| Performance | Maximiser le débit vérifié et réduire le temps total et le tail, sans sacrifier la voie robuste. |
| Sécurité produit | Transfert explicite et visible, aucune permission INTERNET Android, aucun socket en exécution, stockage borné et contenu non exécuté. |

Le système ne peut pas garantir la livraison sous pertes arbitraires, ni que tout appareil résout la matrice. Une diffusion sans feedback ne connaît ni le nombre de récepteurs, ni leurs chunks manquants. L'émetteur s'adapte seulement à ses ressources locales (écran, CPU, VSync) ; le récepteur optimise son propre décodage. La preuve SHA/Merkle établit l'intégrité, pas l'identité de l'émetteur. Débit en Mo/s décimaux ; tailles de chunks en Kio et tests en Gio binaires.

## 2. État de l'art : où travailler plutôt que réinventer

Recherche publique ciblée au 02/12/2026, non exhaustive. Les travaux ci-dessous sont des points de comparaison, pas des autorisations d'exploitation. Les sources web de projets évoluent : épingler le commit et la date avant benchmark.

| Référence | Ce qui existe | Ce qu'il faut comparer |
|---|---|---|
| US5153418A (1992) [S1] | Symboles optiques multirésolution | Notre dynamique, autonomie par voie et reconstruction commune ; ne pas revendiquer la hiérarchie seule |
| Masuda et al., IEICE (2007) [S2] | Transmission optique hiérarchique LED/caméra | Haar et distance de lecture ; comparer les constructions, pas seulement la terminologie |
| PixNet, ACM MobiCom (2010) [S3] | OFDM écran-caméra, jusqu'à 12 Mbit/s rapportés | Budget de contraste, flou et perspective ; ne pas comparer sans matériel et métrique communs |
| InFrame++, MobiSys (2015) [S4] | Multiplexage spatial/temporel, structure hiérarchique | Séparabilité des couches, intégration temporelle ; notre mode est visible et dédié aux données |
| SoftLight, INFOCOM (2016) [S5] | Confiance par bit et rateless adaptatif | Comparer adaptation RX-only et rendement des décisions souples |
| FareQR (2020) [S6] | Récupération des images mixtes | Comparer frontières temporelles et pertes partielles |
| US20200034590A1 / US10691908B2 [S7] | Éléments optiques imbriqués selon la résolution | Lire revendications indépendantes, famille et statut ; ne pas supposer qu'un écran dynamique échappe au brevet |
| EWF, IEEE (2009) [S8] | Codes fontaine à fenêtres expansives | Baseline réparation multi-échelle ; distinguer protection inégale et couverture commune |
| libcimbar / CFC [S9] | Formes, couleurs, fontaine et RX Android | Concurrent de référence en conditions réelles |
| cimbar-bigfile [S10] | Gros fichiers par flux fontaine indépendants | Coût du tail, journal, reconstitution et autonomie |
| Decimen [S11] | QR animé, flux fontaine sans app obligatoire | Baseline simplicité et débit de bout en bout |
| PrismFlow [S12] | Modulation personnalisée, fontaine et écran-caméra | Concurrent architectural ; vérifier état réel et code, ne pas inventer de benchmark |
| RFC 6330 / RFC 6726 / BEP52 [S13] | RaptorQ / diffusion sans retour / intégrité par morceaux | Utiliser les standards correctement ; ne pas revendiquer leurs propriétés comme invention |

Hypothèse centrale : **co-concevoir l'ordonnancement de symboles réparateurs, la modulation imbriquée à plusieurs résolutions et plusieurs cadences, et la politique locale de réception pour maximiser le débit d'information vérifiée sur une population de récepteurs inconnus.** L'originalité et la liberté d'exploitation ne sont pas démontrées. Un résultat négatif est une information scientifique utile.

## 3. R1 — Fontaine multi-voies : un objet, plusieurs projections

### 3.1 Couche logique indépendante de la modulation

L'unité de reconstruction reste le record V1 de taille F = chunk_size + 32*d, K = ceil(F/T), T=256 octets, padding déterministe ; manifest_id de 32 octets. La clé de symbole local est (manifest_id, block_id, ESI). Voie, époque, tuile, source et position ne sont jamais des éléments de cette identité. Les paquets P0 fragmentés et P1 bulk alimentent le même magasin. R1 ne prétend pas modifier RaptorQ : les symboles locaux sont les symboles RFC 6330 exacts. L'expression « fontaine fractale » désigne la distribution à plusieurs échelles, et non une famille de codes prouvée nouvelle.

L'émetteur construit un plan par voie : couverture bijective des blocs à chaque passage, ordre des symboles et plages ESI disjointes pour les réparations. Les sources ESI < K sont volontairement partageables. Éviter les duplications synchrones ; décaler les blocs et permutations entre voies. Les récepteurs rapides combinent les observations, les lents ne doivent jamais avoir besoin d'une voie fine pour terminer. Répéter régulièrement le manifeste sur chaque voie autonome. Une voie fine qui dépend de la géométrie des marqueurs de base reste autonome pour les données, pas nécessairement pour la localisation.

### 3.2 Scheduler de recherche R1-S (pas encore sur fil)

Variables : C blocs, L voies, K symboles/bloc ; rate_l en symboles/s ; poids locaux q_l ; budget de slots manifeste m_l. Diviser le temps local de chaque voie en tours, sans temps partagé RX. Pour un tour r et une voie l, générer une permutation affine des C blocs b=(a*i+c) mod C avec gcd(a,C)=1 ; choisir a et c via SHA-256(manifest_id || domaine ASCII || r_u64be || l_u8). Pour C=1, b=0. Utiliser une méthode uniforme documentée pour tirer a,c ; conserver trace et fixtures. Comparer ordre linéaire initial, permutation, fenêtres de W blocs, et stratégie par symboles systématiques uniques. La clé d'identité ne doit jamais être réutilisée pour des octets différents. ESI RaptorQ limité à 24 bits : planifier avant épuisement, boucler explicitement des réparations identiques (ne pas les déclarer nouvelles), et proposer une extension versionnée si nécessaire. Pour plusieurs diffuseurs, dériver les offsets d'un identifiant local aléatoire ; collisions ESI entre sources équivalent à duplicatas, pas à conflits si même manifeste.

Distinguer couverture par voie et indépendance statistique. L'ordonnancement doit réduire les trous corrélés lorsque deux voies ont des fréquences multiples. Comparer à l'allocation aléatoire à budget égal, pas en ajoutant des bits ou du temps à la variante. Tests : C=1, C premier, C puissance de deux, 40 960 blocs ; entrée au milieu de cycle ; réception seulement d'une voie ; changement de voie, reprise et réception alternée entre écrans. Ne pas promettre un débit constant pour un récepteur qui perd des régions fixes.

### 3.3 Critères R1

- 100 % du fichier reconstructible en B seul en simulation sans pertes, indépendamment de la phase de départ. Sur traces avec pertes, publier taux de fin dans un budget de temps, et cas censurés.
- Plusieurs voies doivent fournir des symboles uniques supplémentaires ; mesurer doublons et gain marginal de chaque voie. Abaisser les détails si cela augmente le débit vérifié de B + détails, pas seulement le taux de décodage des détails.
- Comparer à P0 à même nombre de cellules, cadence, budget FEC et ressources. Mesurer coût CPU, IO et taille journal. Tester deux récepteurs simultanés sans modifier un seul état TX.

## 4. R2 — Réparation locale, régionale et globale sans feedback

### 4.1 Problème et modèle

Lorsque m blocs sur C restent incomplets, une diffusion uniforme de paquets locaux ne cible un bloc incomplet qu'avec probabilité m/C. Une équation XOR de degré d tirée uniformément sur des blocs distincts peut être immédiatement résolue si exactement un des blocs sélectionnés est manquant et si les autres symboles sont connus. Probabilité idéale : C(m,1)*C(C-m,d-1)/C(C,d), ici C(n,k) désigne le coefficient binomial. Approximation pour C grand : d*p*(1-p)^(d-1), p=m/C. À p=1 %, d proche de 100 peut atteindre environ 37 %, contre 1 % avec d=1 ; ce n'est pas un gain de débit garanti. Un XOR de 100 symboles implique jusqu'à 100 lectures, et un bloc incomplet peut néanmoins posséder le symbole visé. Les équations à zéro inconnue sont redondantes ; celles à plusieurs inconnues peuvent être différées. TX ne connaît jamais p. Il faut mixer plusieurs degrés et échelles fixes, puis mesurer.

### 4.2 Proposition R2-Stripe : code extérieur distinct de RaptorQ

Pour éviter de coder un fichier de 100 Gio comme une matrice dense, définir une variable X(b,j) = symbole **systématique** de 256 octets du record V1 au bloc b, position j dans [0,K). Le record contient aussi sa preuve Merkle et son padding ; le reproduire exactement depuis les données vérifiées et la preuve conservée. Ne jamais combiner des ESI de réparation RaptorQ comme s'ils étaient des variables indépendantes. Un paquet extérieur contient Y = XOR des X(b,j) d'un ensemble distinct de blocs à même j. Le décodeur annule les X déjà connus, stocke les équations restantes ; une inconnue isolée devient un symbole systématique candidat pour RaptorQ local. Les candidats extérieurs ne sont pas des données vérifiées ; l'intégrité finale reste Merkle et SHA.

Prévoir 3 classes : fenêtre de 32 blocs, fenêtre de 256 blocs, ensemble global. Degrés candidats {2,4,8,16,32,64,128}, plafonnés à la taille de fenêtre ; ne pas répéter des indices dans un XOR. Paramètres initiaux, non optimisés : 65 % symboles locaux systématiques, 25 % réparations RaptorQ, 10 % extérieurs ; comparaison à 80/20/0 et à 60/20/20. Chaque classe de réparation a un poids fixé au démarrage, jamais ajusté par feedback. Comparer fenêtres alignées, décalées, et permutation indépendante ; pour l'expérience minimale employer l'ensemble global et deux fenêtres alignées, les fenêtres partielles de fin incluses. Garantir une diffusion systématique locale récurrente même si le solveur extérieur échoue.

### 4.3 Identité et format expérimental E3

Avant gel, utiliser un transport de simulation. Le format E3 suivant est une proposition suffisamment précise pour interopérer dans un laboratoire, distincte du Wire V1/V2 : 304 octets message ; tous entiers BE, CRC32C sur 0..299 à 300..303. Offset 0: magic VQ (2), 2: version=3 (1), 3: type=3 EXT_XOR (1), 4: manifest_id complet (32), 36: equation_id u64 (8), 44: payload 256. Equation_id est un compteur unique dans ce profil et ce manifeste ; après redémarrage, repartir à un compteur sauvegardé ou répéter des équations exactement identiques. Pour cette proposition, pas de seed TX distinct : deux émetteurs au même compteur produisent les mêmes équations. Des plages peuvent être assignées localement, pas de négociation. E3 n'est pas un paquet P1 : définir et versionner un mapping PHY distinct avant toute émission. Aucun parseur V1/V2 ne doit accepter silencieusement E3. Prévoir RS/LDPC pour l'enveloppe physique, documenter tailles et vecteurs avant intégration.

Dérivation déterministe proposée : s = SHA256(ASCII 'VQ-R2-STRIPE-v1' || manifest_id || u64be(equation_id)). À partir de counter=0, utiliser un flux de SHA256(s || u64be(counter)), incrémenter à chaque digest, consommer ses quatre mots u64 BE de gauche à droite sans les réutiliser ; rejeter valeurs >= floor(2^64/n)*n pour tirer uniformément dans [0,n). Sélectionner la classe via equation_id mod 3 (32,256,C), puis tirer dans cet ordre la fenêtre parmi ceil(C/W) et j parmi K, avec W=min(C, taille de classe), y compris si la borne de tirage est 1. Degré via une liste cyclique [2,4,8,16,32,64,128] indexée par floor(equation_id/3) mod 7 ; plafonner au nombre de blocs de la fenêtre. Tirer sans remplacement par Fisher-Yates partiel ou rejet pour petits degrés ; pour interopération laboratoire utiliser uniquement rejet séquentiel avec ensemble des indices déjà choisis, y compris pour une fenêtre à un seul bloc. Trier les blocs avant IO ; XOR commutatif. Les valeurs sont dérivées sans mettre C éléments en RAM. Oracle `research_vectors.py` fournit des exemples exacts (dimensions C,K synthétiques indépendantes du petit manifeste utilisé comme seed ; ce ne sont pas des sessions valides complètes). Le coût d'un degré élevé doit être mesuré et peut justifier un nouveau profil de distribution, pas une modification silencieuse.

### 4.4 Moteur de résolution borné et reprise

Stocker E3 avec CRC local et index disque (manifest_id,equation_id). Pour chaque équation, maintenir un résidu XOR, liste d'inconnues et index inverse des variables ; persister par lots. Conserver les preuves Merkle des blocs vérifiés jusqu'à fin, pour reconstruire les symboles connus. Si une variable est connue uniquement via une hypothèse non vérifiée, conserver sa provenance et n'utiliser la propagation spéculative que dans un espace de travail réversible ; MVP R2 : éliminer uniquement avec des records vérifiés ou des sources locales reçues dont CRC est valide, tracer les dépendances. Une preuve échouée exige quarantaine et réinitialisation de la composante affectée avec les observations originales ; aucune propagation irréversible d'une erreur. Ne jamais faire passer un CRC pour une preuve d'authenticité.

Budget par défaut : 64 Mio en RAM pour R2, 128 équations résolues en vol, 2 jobs FEC, disque temporaire comptabilisé dans le plafond existant. Limiter la taille du graphe actif par fenêtres et sélectionner les équations à faible degré résiduel ; écrire le reste sur disque avec politique d'éviction mesurée, comptabilisée. Ne pas construire une matrice globale dense ni rescanner 100 Gio à chaque équation. Évaluer peeling, élimination creuse bornée, cache des records vérifiés, lecture groupée des stripes. Si le coût R2 détruit le débit, désactiver R2 localement et poursuivre la réception locale. Pour un fichier vide ou un seul bloc, R2 est inutile ; désactiver l'extérieur dans le plan de production.

### 4.5 Expériences et critères

Simuler m/C=50/10/1/0,1 %, trous aléatoires et contigus, offsets et pauses longues ; comparer trois stratégies à nombre total d'octets émis identique. Pour 1/10/100 Gio logique, utiliser état par bloc et traces de symboles ; ne pas allouer chaque octet en RAM. Valider algorithme réel avec contenu aléatoire et XOR exact sur plusieurs petits fichiers. Mesurer p50/p95 du temps 95→100 %, temps total, taux de fin avant deadline, IO par octet utile, degré résiduel, mémoire, énergie si mesurable. Objectif R2 : p95 tail réduit d'au moins 30 % sur corpus défini, sans baisse >10 % du débit médian global ni violation budget ; ce seuil est une décision de recherche, pas une promesse. Si le modèle idéal ne se traduit pas en gain, conserver le carrousel simple et documenter pourquoi.

## 5. R3 — Modulation spatio-temporelle multi-échelle

### 5.1 Construction physique et budgets

P0/P1 définissent la base spatiale. R3 expérimente un tenseur Haar séparable 2D × temps : S(x,y,t)=B(x,y,t)+sum a_l c_l psi_x psi_y phi_t. Les coefficients grossiers restent constants sur une fenêtre longue ; les détails spatiaux ont moyenne nulle dans chaque parent. Les détails purement temporels ont somme nulle sur une fenêtre entière, mais une caméra asynchrone n'intègre pas forcément une fenêtre entière. Par conséquent ne jamais faire dépendre la voie B de l'annulation temporelle seule. Préserver la marge de décision instantanée de B et vérifier chaque état sans clipping : somme des amplitudes maximales par pixel < distance de B à 0/1. Pour P0 B=0,30/0,70 et a=0,055, puis deuxième étage a=0,025 : bornes exactes 0,060..0,940. Tout ajout temporel doit tenir dans la marge restante ou réallouer les amplitudes et versionner le profil.

R3-A : les voies fines changent à des cadences divisant la cadence de présentation réelle. R3-B : ondelettes temporelles équilibrées + pilotes d'époque. R3-C : PAM4/Gray ou chroma en complément ; couleur jamais obligatoire. R3-D : comparer DCT/OFDM avec maîtrise du PAPR, sans prétendre qu'Haar est optimal. Tester les variantes séparément. Étalonnage du couple écran-capteur via LUT monotone, estimation locale de contraste, fond parasite, matrice de mélange des coefficients, régularisation. Le gamma, flou, moiré et rolling shutter détruisent l'orthogonalité idéale ; une moyenne de pixels YUV gamma-codés n'est pas une moyenne lumineuse.

### 5.2 Observation asynchrone et reconstruction

Pour une ligne y, l'exposition couvre [t0+y*t_readout/H, t0+y*t_readout/H+t_exp]. L'écran a son propre scanout et son PWM éventuel. Le RX n'a pas accès à l'horloge TX ; il estime les transitions via pilotes, résidus et captures successives. L'epoch est un indice optique, pas une date universelle. Tester plusieurs orientations et vitesses de lecture ; ne pas déduire le readout du FPS seul. Segmenter la tuile, marquer les octets ambigus comme effacements, tenter RS indépendamment par voie. Éviter un CRC global de frame. Accumuler plusieurs observations uniquement après identification fiable de la même tuile/voie/epoch, avec gestion du wrap et du redémarrage TX. Si l'identité est ambiguë, ne pas fusionner. Dans les premières versions, accepter la perte de régions plutôt que produire de faux paquets.

Proposition de pilote R3 (expérimental) : bande verticale des deux côtés d'une tuile, code Gray d'un compteur d'époque modulo 64 + bit de parité, répétée en haut/bas, pilotage de contraste local. Évaluer si le surcoût spatial est acceptable, si l'identification des voies rapides est suffisante et si une transition de plusieurs bits via capture est possible. Avant gel, définir emplacements exacts et code de protection dans un ADR ; aucune compatibilité binaire implicite avec P0. Les marqueurs statiques restent disponibles en permanence.

### 5.3 Simulateur et tests

Générer S(t) en lumière linéaire ; appliquer réponse écran, sous-échantillonnage, distorsion projective, PSF, mélange temporel, exposition glissante, réflectance additive, LUT/ISP, bruit, compression et rééchantillonnage. Simuler les lignes caméra AVANT remise à plat. Paramètres enregistrés en JSON, seed et hash du corpus. Tester 10/20,15/30,30/60,60/120 états/s selon écran et capteur ; tester ratio et phase non entiers, pertes de présentation, jitter, frames dupliquées et changement de fréquence. Tests de séparation : toutes combinaisons de signes à l'échelle 2×2 ; échantillons aléatoires récursifs ; moyenne parent exacte en domaine linéaire ; pas de clipping ; B seul complète même objet avec détails actifs. Tester le décodage de portions de captures mixtes face à baseline qui les rejette. Le gain R3 doit être chiffré à débit d'émission identique, y compris les pilotes. Une ondelette temporelle n'ajoute pas gratuitement des degrés de liberté.

## 6. R4 — Débit informationnel et adaptation uniquement RX

### 6.1 Mesures de nouveauté, pas de faux débit

Mesurer séparément (a) bits physiques tentés/s, (b) octets CRC acceptés/s, (c) symboles complets uniques/s, (d) nouveaux octets systématiques ou équations de rang utile estimé/s, (e) octets chunks vérifiés/s, (f) octets fichier final vérifié/temps mur. Pour RaptorQ, un ESI nouveau n'est pas une preuve d'indépendance ; ne pas afficher un rang exact si la bibliothèque ne le fournit pas. Distinguer estimation de travail utile et débit final. Le progrès UI principal est exclusivement somme des octets exacts des chunks vérifiés / taille. Pour garder la UI vivante, montrer aussi un indicateur secondaire de symboles uniques et chunks partiels. Aucun compteur de données simulé dans l'application réelle.

### 6.2 Contrôleur local

État par candidat caméra : résolution, FPS effectifs, temps d'exposition effectif, ISO, focus, ROI, format de sortie, échelles actives, charge CPU/GPU, mémoire, température, taux de CRC, nouveautés, verified bytes. D'abord auto puis verrouiller AE/AF/AWB si disponible ; sonder capacités Camera2 et résultats réels, ne jamais présumer que 4K60 YUV ou high-speed manuel est possible. La résolution maximale n'est pas forcément le meilleur choix. Faire l'expérience à paramètres inchangés durant une fenêtre de 3 à 10 s ; explorer un seul paramètre à la fois, garder un cooldown de 10 s et hystérésis. Utiliser une fenêtre plus longue pour valider un changement car les commits de chunks sont discontinus.

Score initial proposé : J = débit utile proxy (symboles locaux complets uniques de blocs non vérifiés, pondérés par utilité estimée + réparation extérieure estimée) - lambda*CPU - mu*thermal - nu*backlog. Normaliser unités avant calcul, enregistrer poids et toutes composantes. À la fin du transfert le score doit aussi tenir compte du tail, du taux de doublons et du temps de vérification. Pour la décision de production, comparer au débit réellement vérifié sur fenêtre longue et ne pas privilégier un proxy qui augmente pendant que le progrès stagne. Mode Stable privilégie faible erreur et température ; Turbo maximise J dans les limites matérielles ; Manuel ne modifie que réglages supportés. Aucun score n'est transmis à TX.

### 6.3 Décisions souples

Pilotes par voie → estimateur de moyenne/bruit/crosstalk → LLR par bit (modèle gaussien initial, calibrer sur données). En cas de modèle mal calibré, utiliser effacements RS. P0 : convertir bits incertains en octets effacés ; RS puis CRC. R3/R4 : LDPC standard ou décodage soft de code court versionné, pas de remplacement opaque. Combiner des LLR uniquement pour observations du même symbole identifié, avec plafonnement pour éviter surconfiance et prise en compte de corrélations. Une observation partielle reste dans un cache borné ; expiration et perte comptabilisées. Ne pas injecter directement des bits incertains dans RaptorQ comme des paquets valides. Une erreur de bit dans une équation peut contaminer beaucoup de blocs, donc CRC et vérification cryptographique obligatoires.

## 7. Intégration : interfaces et jalons de sortie

Garder P0 et P1 interopérables avec leurs formats respectifs. Architecture : `Observation {tile,lane,epoch?,sample,confidence}` → `ValidatedPacket` → `SymbolStore` → `LocalDecoder` / `OuterDecoder` → `VerifiedChunk` → `ContentStore`. Le core Rust ne dépend ni de Camera2 ni d'une fenêtre graphique. Interfaces `SchedulePolicy`, `Modulator`, `Demodulator`, `RepairPolicy`, `AcquisitionPolicy` séparées ; API de métriques commune. P1+ sous feature flags, aucune évolution expérimentale imposée aux anciens récepteurs. `ADR` pour chaque changement filaire ou de stockage, et fixtures distinctes. En mode laboratoire, CLI replay d'images et simulation ; en mode produit, aucun chemin artificiel pour injecter des progrès.

| Jalon | Condition de passage |
|---|---|
| M0 | Build réel, fixtures V1 et recherche vérifiées, environnement et blocages listés. |
| M1 | Transport hors optique : 1/10 Gio logique, journal, reprise, bornes, test de corruption. |
| M2 | P0 synthétique : détection, B seul et 4 voies, test offsets et pertes ; CLI encode/decode. |
| M3 | TX Windows et RX Android installables si environnement disponible ; transfert physique de 1 Mio puis 100 Mio, reprise réelle et SHA. |
| M4 | Baselines et mesure de goulets. P1 Turbo pour dépasser P0, test de non-régression B. |
| M5 | R1 et R2 en simulation d'abord ; implémentation R2 physique seulement si gain et mapping E3 gelé. R3/R4 par expériences indépendantes. |
| M6 | 1 Gio physique, test longue durée, reprise à 15/60/95 %, deux récepteurs et 3 téléphones/2 écrans si disponibles. Objectif 0,5–1 Mo/s utile ; 5 Mo/s stretch. |
| M7 | 10 Gio physique si débit et temps disponibles ; 100 Gio logique ; protocole documenté, rapports et installation. |

Ce nouvel ordre remplace celui de la section 14 du dossier 0.1. Le test 1 Gio P0 ne doit pas bloquer toute optimisation : au plafond P0 ~30 ko/s, il prend près de 10 h. La revendication « gigaoctets validés » reste interdite avant un vrai transfert 1 Gio vérifié. Réussir d'abord 100 Mio réels avant R&D à grande échelle. Si aucun matériel n'est accessible à l'agent, tests physiques NOT RUN et protocole manuel détaillé, pas de faux résultat.

## 8. Banc d'essai et critères de rupture

Même écran, téléphone, distance, angle, luminosité, payload incompressible et durée ; comparer P0/B, P0/4 voies, P1, binaire dense, PAM4, QR animé, libcimbar/CFC, Decimen et PrismFlow quand exécutables. PixNet/SoftLight/FareQR : comparer mécanismes et publications séparément, réimplémenter seulement si faisable et documenter écarts. Répéter au moins 5 fois le benchmark de débit par configuration ; simulations de tail au moins 100 seeds et intervalles d'incertitude. Publier échecs et observations censurées. Fixer la charge avant essai ; aucune sélection rétrospective des meilleurs runs comme résultat principal. Captures/vidéos locales avec consentement de l'opérateur. Traces JSONL : run_id, commit, version, matériel, écran, mode caméra demandé/effectif, heures de début/fin, octets uniques, octets vérifiés, symboles/duplications, pertes, CPU, RSS, thermique, reprise, hash attendu/réel. Pour gros fichiers, distinguer générateur logique et fichier réellement reçu physiquement.

Critères de recherche proposés : gain de débit vérifié ≥2× par rapport au meilleur concurrent testé à matériel identique ; B seul sans régression de >10 % face à B sans détails ; R2 tail p95 réduit ≥30 % avec temps total non dégradé >10 % ; reprise sans perte des chunks vérifiés ; temps CPU/RAM borné ; aucun chemin réseau. Les seuils sont des cibles et peuvent être révisés par ADR argumenté, pas des faits. Si un mode binaire dense dépasse toutes les modulations complexes, le publier ; conserver la hiérarchie uniquement si elle apporte un bénéfice multi-récepteur mesuré.

## 9. Dossier d'antériorités et méthode de preuve

Pour chaque variante, rédiger une fiche : problème, caractéristiques exactes, antériorité la plus proche, différence technique, hypothèse falsifiable, baseline, métriques, résultats, limites et décision. Construire un tableau de revendications indépendantes par famille (US/EP/WO), pas seulement les titres ; vérifier statuts sur registres officiels et dates de priorité. Ne pas traiter une application publiée comme un brevet délivré. Pas de conclusion juridique sur une recherche documentaire seule. L'innovation potentielle réside dans l'interaction entre la hiérarchie spatio-temporelle et le scheduler / moteur de réparation, pas dans l'addition de mots « fractal », « torrent » et « IA ». Conserver documentation datée et journal des expériences, ne pas publier les détails potentiellement brevetables sans décision du porteur. VORQALUX reste un nom provisoire dont la disponibilité juridique n'a pas été établie.

## 10. Sources vérifiées / références de départ

[S1] https://patents.google.com/patent/US5153418A/en

[S2] IEICE, Hierarchical Coding Scheme for Optical Wireless Communication Using LED Traffic Light and High-Speed Camera, septembre 2007 : https://search.ieice.org/bin/summary.php?abst=j&category=A&id=j90-a_9_696&lang=1&year=2007 ; expérience IEEE 2007 : https://research.tcu.ac.jp/en/publications/experiment-on-hierarchical-transmission-scheme-for-visible-light-/

[S3] Perli et al., PixNet, MobiCom 2010 : https://groups.csail.mit.edu/netmit/wordpress/wp-content/themes/netmit/papers/full_paper5_pixnet.pdf ; description https://lacuna.tiptreesystems.com/work/pixnet

[S4] Wang et al., InFrame++, MobiSys 2015 : https://researchportal.hkust.edu.hk/en/publications/inframe-achieve-simultaneous-screen-human-viewing-and-hidden-scre-2/

[S5] Du, Liando, Li, SoftLight, INFOCOM 2016 : https://researchportal.hkust.edu.hk/en/publications/softlight-adaptive-visible-light-communication-over-screen-camera/

[S6] FareQR, 2020 : https://hhannuaa.github.io/papers/sec_fareqr_2020.pdf

[S7] https://patents.google.com/patent/US20200034590A1/en ; https://patents.google.com/patent/US10691908B2/en

[S8] Expanding window fountain codes for unequal error protection (2009) : https://ieeexplore.ieee.org/abstract/document/5281732

[S9] https://github.com/sz3/libcimbar ; https://github.com/sz3/cfc

[S10] https://github.com/peipei-labs/cimbar-bigfile

[S11] https://optical-transfer.tongatron.org/guide/project/ ; https://github.com/tongatron/decimen-optical-transfer

[S12] https://github.com/jduartedj/prismflow

[S13] https://www.rfc-editor.org/rfc/rfc6330.html ; https://www.rfc-editor.org/rfc/rfc6726.html ; https://www.bittorrent.org/beps/bep_0052.html

Les notices, résumés, dépôts et pages de brevet ci-dessus ont servi à identifier les antériorités. Cette révision ne prétend pas avoir analysé intégralement chaque article ni chaque revendication. Les chiffres des concurrents ne sont pas des benchmarks VORQALUX. Aucun résultat de performance matérielle n'est fourni.
