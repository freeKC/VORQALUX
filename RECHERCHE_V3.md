# VORQALUX — Spécification R&D 0.3
**2 décembre 2026 | Écran vers caméra | Blockchain sans blockchain, inspiration AV2, réception wearable**

## 1. Décision de conception et ordre normatif

VORQALUX est un modem de diffusion optique visible et unidirectionnel, non une blockchain, un codec vidéo ou un protocole réseau. Son objectif est la reconstruction exacte de fichiers de plusieurs gigaoctets, sur matériel grand public hétérogène, avec reprise à toute phase et sans retour. Première livraison : Windows TX + Android RX. Les lunettes connectées deviennent une cible de réception de première classe dans l'architecture, sans retarder le premier transfert physique.

Ordre : README_AGENT.md (mission et ordre de travail) ; ce document (extensions et arbitrages V3) ; RECHERCHE_V2.md (R1–R4/E3) ; DOSSIER.md (formats filaires P0/Wire V1 et P1/Wire V2, UI, stockage) ; BENCHMARK.md + QUALIFICATION_V3.md (preuves). Le dossier V3 ne crée pas automatiquement un Wire V3. Les formats existants et fixtures V1/V2 sont immuables. R5–R13 sont des expériences isolées, sauf l'abstraction d'acquisition et les invariants de sécurité produit. Un nouveau profil sur fil nécessite ADR, identifiant distinct, vecteurs, parser borné, stratégie de découverte et tests d'interopérabilité. Ne jamais afficher une matrice R&D incompatible en la déclarant P0.

| Invariant | Conséquence |
|---|---|
| Aucun retour vers le TX | Pas d'ACK/NACK, QR retour, capteur de feedback, requête de chunk, réseau ou télémétrie TX/RX ; adaptation RX purement locale. |
| Une diffusion, plusieurs matériels | La voie B porte métadonnées et couverture intégrale de l'objet ; les voies fines accélèrent, jamais indispensables. |
| Temps asynchrone | Découverte, identification des symboles et manifeste récurrents ; aucune dépendance au début d'une vidéo ou à une image clé unique. |
| Intégrité de bout en bout | Seuls les octets prouvés entrent dans le cache fiable ; SHA-256 final avant export. Un CRC n'est pas une authentification. |
| Gros objets | IO 64 bits, RAM et files bornées, stockage temporaire contrôlé ; test 100 Gio logique puis 1/10 Gio physiques selon matériel. |
| Pas de magie blockchain | Pas de registre distribué, consensus, jeton, service de disponibilité, RPC ni preuve de travail. |
| Compatibilité réelle | Capacité détectée à l'exécution ; aucun claim universel si l'optique, le SDK ou les permissions l'empêchent. |

## 2. Vue d'ensemble de la pile

TX : fichier explicitement choisi -> lecture streaming -> manifeste V1 et records -> RaptorQ / scheduler R1 -> tuiles et FEC -> modulation Haar P0/P1 -> écran. Branches R&D : catalogue de contenu R5/R9, code produit R6, preuves R7/R10 et réparation R8. Toutes les branches doivent être comparées à ce pipeline minimal.

RX : source caméra interchangeable -> timestamps et plan Y -> repérage écran / homographie -> ROIs / tuiles / probabilités -> paquets validés -> magasin de symboles -> décodeur local / extérieur -> vérification -> stockage de chunks -> fichier final. Le moteur de données ne dépend ni de la caméra ni du codec d'enregistrement. Les mesures d'utilité remontent seulement au contrôleur local d'acquisition. La reprise et le cache ne dépendent pas de la source caméra. Aucun module ne doit créer un canal vers l'émetteur.

## 3. R5 PHOTON-DAG — contenu adressé et cache fiable

### 3.1 Séparer trois identités

- `manifest_id` : identité du plan de reconstruction exact, inchangée pour V1/V2. Elle lie les paramètres, l'ordre, les preuves et les symboles ; deux manifestes différents ne partagent pas des ESI par simple égalité de fichier.
- `file_sha256` : SHA-256 exact de la suite d'octets du fichier, stable entre profils, indépendamment du nom. L'export final est vérifié sur cette empreinte.
- `blob_id` : SHA-256 du domaine ASCII `VQ3-BLOB` suivi d'un octet nul, de la longueur u64 big-endian puis des octets exacts. Cette identité est indépendante de la position et du fichier. Ne pas la confondre avec les feuilles Merkle positionnelles de V1.

Les chunks V1 validés peuvent alimenter un CAS (content-addressed store) local sans changer le wire. Cache optionnel, privé, index SQLite, fichier blob immuable ; rehash à la lecture si intégrité douteuse, transaction et fsync avant référence durable. Limite configurable initiale 2 Gio ou espace disponible inférieur, LRU des blobs non épinglés, suppression explicite ; chunks des sessions actives épinglés ou conservés séparément. Éviter la double copie en utilisant un emplacement canonique si faisable. Le cache ne doit jamais provoquer une perte de progression après crash. Pas de cache global synchronisé.

### 3.2 Catalogue de recherche D1

V1 ne diffuse pas nécessairement toutes les identités de blobs sous une forme permettant une découverte rapide du cache. Ajouter un catalogue expérimental séparé, authentifié par un engagement du manifeste étendu. Ne pas accepter un catalogue non lié au manifeste. Baseline : chunks fixes 256 Kio ; variante FastCDC moyenne 256 Kio, min 64 Kio, max 1 Mio, paramètres et implémentation épinglés par ADR. Les longueurs et offsets sont explicites, la segmentation n'est jamais inférée du cache.

Format logique D1 de laboratoire (pas encore sur fil) : en-tête `VQD1`, u64 taille totale, u64 nombre d'entrées, file_sha256 (32 octets), puis entrées ordonnées de 48 octets : offset u64 BE, length u64 BE, blob_id 32 octets. Pour le fichier vide : zéro entrée. Toute entrée a longueur >0 ; offsets contigus, pas de dépassement u64, somme exacte et nombre borné. Dériver `catalog_id=SHA256(b'VQ3-CATALOG\0' || catalogue canonique)` où `\0` représente un unique octet nul. Vérifier intégralement le catalogue en streaming avant de réutiliser les données. Pour 10 Gio à 256 Kio, environ 1,97 Mo de table ; à 100 Gio environ 19,7 Mo : budget mesurable, jamais chargé intégralement sur un wearable. La version paginée ultérieure ajoute une racine d'engagement signée ou liée au manifeste et preuves de pages ; le profil D1 simple ne prétend pas authentifier les pages avant achèvement du catalogue.

Le catalogue doit être diffusé de façon répétée avec code d'effacement et couverture B. Un RX froid doit pouvoir recevoir tout l'objet sans cache ; un RX chaud vérifie les hits locaux et compte séparément octets réutilisés et octets reçus optiquement. L'utilisateur doit approuver la session avant toute écriture massive. Aucun index de cache ne quitte le RX.

### 3.3 Conversion vers les records

Pour exploiter R2-Stripe, les variables X(b,j) de V2 sont des symboles des records exacts incluant leur preuve positionnelle et padding. Un blob connu ne donne pas cette preuve. Pour un manifeste V1, utiliser le chunk connu seulement quand le nouveau catalogue authentifié permet de reconstruire les preuves V1 exactes (hashes positionnels, ordre, arbre et padding normatifs), ou quand la preuve correspondante est reçue et vérifiée. Le nouvel arbre et le root V1 doivent correspondre. Ne jamais substituer la preuve du fichier précédent. Pour FastCDC, introduire un format de record versionné distinct et mapping déterministe ; pas de mélange silencieux avec V1. Pour tester la réutilisation, construire d'abord un banc logique D1 hors optique.

## 4. R6 PHOTON-CUBE — correction des erreurs structurées

Celestia étend une matrice de shares par Reed-Solomon selon lignes et colonnes [V3-S1]. L'idée est antérieure ; sa transposition doit exploiter la géométrie des pertes optiques plutôt que copier le taux de redondance de Celestia. Une parité par axe peut sauver des effacements structurés, mais la parité est elle-même soumise au canal.

### 4.1 Code produit expérimental

Un groupe fini de symboles source de même taille T (256 octets pour le laboratoire) forme une matrice kx × ky ou un tenseur kx × ky × kt. Identifier chaque groupe par manifeste, génération, profil et origine dans le plan de symboles ; ne pas coder ensemble des types ou tailles hétérogènes. Appliquer le code systématique RS(n_i,k_i) indépendamment par axe, sur GF(256), par colonne d'octets, via une bibliothèque auditée. Choisir et figer matrice génératrice, polynôme, ordre des axes, ordre des coordonnées et padding avant échange. `n_i <=255`. Taux total = produit k_i/n_i ; pour 16+2 sur deux axes, 79,0 % utiles ; trois axes, 70,2 %. La redondance 26,6 % / 42,4 % est relative aux données source, pas au volume total. Commencer petit : 8×8×4 avec 1 parité par axe (XOR), puis RS(18,16) × RS(18,16), puis temporel si gain.

Oracle V3 : code produit XOR à une parité par axe, coordonnées de lexicographie (dernier axe le plus rapide), extension par axes 0,1,2. Pour chaque ligne d'un axe : si exactement une valeur inconnue et toutes les autres connues, XOR des autres ; répéter jusqu'à point fixe. Si toutes connues, vérifier syndrome XOR=0 ; incohérence -> quarantaine. Le solveur ne prétend pas résoudre toute configuration d'effacements (ex. rectangle 2×2 perdu en 2D) ; ne pas confondre un point fixe incomplet et une reconstruction valide. Le test RS complet est à implémenter, pas couvert par cet oracle.

### 4.2 Mapping spatial/temps et protection de la voie B

Un plan déterministe répartit les symboles sources et parités dans les tuiles et époques ; tester mapping raster, entrelacement lignes/colonnes, permutations seedées, répartition de parités temporelles et géographiques. Une ligne logique ne doit pas nécessairement correspondre à une ligne d'écran. Garder les groupes courts (latence initiale faible), redondance indépendante par voie autonome, jamais de parité critique B exclusivement en couche fine. P0 RS interne reste nécessaire pour erreurs de lecture ; code produit traite les paquets effacés après validation. Les coefficients de correction ne sont pas eux-mêmes des niveaux de gris. RaptorQ extérieur demeure la baseline ; éviter triple FEC inefficace. Mesurer à nombre de bits physiques et contraste égaux.

## 5. R7 PHOTON-TREE — arbre de données et de réparation vérifiable

Coded Merkle Tree (CMT, 2019/2020) applique des codes parcimonieux sur plusieurs niveaux d'une structure cryptographique [V3-S2]. Secure Fountain (SeF, 2019) combine stockage distribué et fontaines [V3-S3]. Ces travaux sont des antériorités, pas notre invention. Ne pas prétendre avoir transposé leurs garanties de disponibilité adversariale à une liaison optique. Notre enjeu : authentifier assez tôt les variables et isoler la contamination, sous budget optique limité.

Étape A : Merkle V1 conservé. Étape B : catalogue D1 et pages authentifiées ; répéter engagements et métadonnées sur B ; chaque chunk validé indépendamment. Étape C : comparer CMT ou une architecture inspirée, code sparse hiérarchique dont les nœuds de réparation sont définis exactement. Pour des équations pré-calculées finies, engagement Merkle sur (profil, génération, coordonnées, coefficients déterministes, payload), preuves groupées ou multiproofs. Le manifeste engage la racine avant réception des équations. Cela ne couvre pas une fontaine arbitrairement longue sans nouvel engagement ; ne pas affirmer le contraire. Une racine non authentifiée à l'utilisateur ne prouve pas l'identité de l'émetteur. Pour authentification facultative, clé publique Ed25519 préalablement connue ou sélection manuelle d'une empreinte, signature locale du manifeste ; pas d'infrastructure distante.

Politique initiale : paquets CRC valides mais équations non authentifiées restent en espace provisoire par source/génération ; si reconstruction Merkle échoue, journaliser et isoler le lot, tester reconstruction depuis symboles locaux ou lot alternatif, limiter retries et ressources. Aucune équation suspecte n'écrit le cache fiable. Un morceau validé n'est jamais annulé par une équation contradictoire. Tester injection d'un seul symbole CRC correct mais faux. Ne pas promettre la résistance à un émetteur malveillant qui contrôle toute la lumière.

## 6. R8 PHOTON-REPAIR — ordonnancement et réparation à coût borné

R2-Stripe reste le premier code extérieur expérimental. Ajouter des familles de réparation inspirées des LRC et de la disponibilité de données. Le nombre de lectures pour un XOR de degré d est jusqu'à d, pas gratuit. Garder le RX capable de terminer à partir de la fontaine locale seule. TX dispose uniquement de l'objet et de son temps local ; aucun état d'avancement des RX.

Plan de laboratoire : (i) baseline carrousel + RaptorQ local ; (ii) R2 mix degrés 2,4,8,16,32,64,128 ; (iii) variantes fenêtres géographiquement contiguës 8/32/128 chunks, stripes sur toute la taille, groupes hiérarchiques ; (iv) variante LRC avec récupération locale faible degré et complément global. Budget initial comparer 0/5/10/20 % du payload extérieur, égalité d'octets émis, coût CPU/IO, mêmes pertes appariées. En fin de fichier, probabilité d'une équation à exactement une inconnue = d*p*(1-p)^(d-1) sous modèle indépendant, et non le gain réel. Le TX ne connaît pas p. Rejeter une variante qui améliore le tail mais dégrade nettement le temps de fin total.

Optimisations RX : index des variables manquantes, file de peeling, batch des lectures par blob/record, cache LRU d'entrées, annulation de variables connues, limites sur degré, mémoire, nombre d'équations par génération et débit d'écriture. Persister des équations normalisées avec provenance, état et checksum, ou recomposer après crash à partir d'un journal. Le rang exact n'est affiché que si calculé ; sinon proxy nommé. Solver dense uniquement sur petits groupes bornés. Choix initial : au plus 256 variables par équation et 32 Mio pour cache solver hors buffers existants, ajuster après profiling. Si budget épuisé, evict réparations redondantes en comptant les pertes ; le socle doit toujours fonctionner.

## 7. R9 PHOTON-DELTA — transfert avec connaissance préalable inconnue

FastCDC [V3-S4] améliore la stabilité des frontières après insertion/suppression ; IPFS inspire les identifiants par contenu. Mais sans canal retour, l'émetteur diffuse encore la totalité de l'objet et ne sait pas ce qui est connu. Ne pas afficher « seuls 100 Mo sont envoyés » pour un dossier 10 Go modifié à 1 %. Mesurer séparément volume optique émis jusqu'à achèvement, volume capté et vérifié, et cache réutilisé. Un RX avec cache peut finir tôt si les équations reçues couvrent les inconnues ; aucun gain déterministe pour tous les ensembles de cache.

Banc : versions A/B de fichiers (insertions en tête, milieu, suppression, remplacement, permutation, aléatoire compressé), taux de recouvrement 0/25/50/90/99 %, chunks fixes vs FastCDC. Diffusion unique et identique pour RX froid et chaud, scheduler local RaptorQ/R2/R8. Mesurer bootstrap du catalogue, cache hits validés, temps jusqu'à premier et dernier chunk, coût hashing/IO, volume TX émis et gain sur temps total. Évaluer les cas où le catalogue coûte plus que le gain (petits fichiers, données chiffrées/compressées). Conserver le mode V1 sans catalogue comme référence. Une variante delta spécialisée supposant une base précise doit indiquer cette dépendance et ne jamais remplacer le flux universel autonome.

## 8. R10 PHOTON-COMMIT — authentification compacte

PeerDAS EIP-7594 utilise des engagements polynomiaux et preuves KZG de cellules [V3-S5]. Cela ne permet pas de vérifier directement une combinaison XOR arbitraire sur GF(2^8) : les corps et constructions diffèrent. Comparer Merkle par chunk, multiproof, engagements par génération, KZG sur un profil de symboles compatible, éventuellement MAC/signatures homomorphes via publications et bibliothèques vérifiées. KZG implique paramètres et coûts de pairing ; jamais de crypto maison. Aucune dépendance blockchain ou réseau. En laboratoire, mesurer octets d'engagement + preuves + métadonnées par symbole, ms de vérification, RAM, énergie et échec d'authentification ; tenir compte de la distribution des paramètres et de la confiance dans la racine. Critère : gain net de débit vérifié et résistance accrue à la pollution, pas seulement 48 octets au lieu de 320. Merkle reste défaut si gain non démontré. DAS par échantillonnage ne prouve pas qu'un fichier complet a été reçu et n'est pas un substitut à SHA final.

## 9. R11 PHOTON-CODEC — enseignements d'AV2

AV2 v1.0.0 (28 mai 2026, annonce AOMedia du 9 juin) est un standard de codage vidéo, notamment pour contenus d'écran, AR/VR et sous-images [V3-S6/S7]. Ses mécanismes inspirent une architecture, pas une obligation de transporter un bitstream AV2. Un fichier arbitraire compressé ou chiffré est proche de l'entropie maximale : ni AV2 ni un codec quelconque ne crée de capacité supplémentaire. Une compression vidéo avec pertes peut détruire la modulation. Ne pas encoder les paquets optiques en AV2 dans le chemin direct ; affichage GPU sans compression intermédiaire.

| Héritage vidéo | Expérience VORQALUX |
|---|---|
| Partition récursive et sous-images | Tuiles et sous-tuiles autonomes, pilotage local, ROI masquées en effacements. |
| Transformées | Haar comme référence ; comparer Walsh-Hadamard, DCT basse fréquence et binaire dense. |
| Temporalité et points d'accès | Époques indépendantes, pilotes périodiques ; pas de dépendance à un long GOP. |
| Mouvement | Suivre les marqueurs et la pose de l'écran ; prédire la géométrie, pas deviner des octets aléatoires. |
| Régions d'intérêt | Traiter d'abord les tuiles nettes et visibles, sans modifier la diffusion. |
| Rate-distortion | Maximiser débit vérifié sous contraintes de ressources et de stabilité, non qualité visuelle. |
| Scalabilité et profils | Décodage par voies, résolution et cadence ; découverte de profils robuste et versionnée. |

### 9.1 Modulation robuste aux codecs (profil laboratoire C)

Les lunettes peuvent fournir seulement des frames reconstruites après compression inconnue, downscale, 4:2:0, traitement ISP et duplication/perte d'images. Créer un mode plus robuste : luminance SDR, grands modules, détails à contraste contrôlé et moyenne conservée en domaine linéaire, marqueurs/pilotes répétés, horloges lentes B, paquets régionaux. Ne pas utiliser les différences 1 LSB ou une chrominance fine comme données indispensables. P0 reste le profil de référence ; C n'est activé qu'au TX par choix local et doit être décodable par un RX C, pas prétendument P0 compatible si géométrie différente. Dans C, B couvre tout. Le chemin RX doit détecter profondeur effective, gamme Y limitée/complète, strides, rotation, scaling et compression connue ; les inconnues restent inconnues. Mesurer LUT à l'aide de pilotes, pas supposer que le Y compressé est linéaire.

Créer un pipeline de perturbations reproductible : PNG/rendu brut -> H.264, HEVC, AV1, AV2 si encodeur/décodeur réellement disponible -> décodage -> décodeur optique. Tester 720p/1080p, 15/30/60 FPS possibles, CRF/QP et débits variés (ne pas assimiler les valeurs CRF entre codecs), YUV420 et YUV444 quand disponibles, rééchantillonnage, B-frames, GOP, pertes et seek. FFmpeg ne garantit pas AV2 installé ; inspecter `ffmpeg -encoders`, `-decoders`, bibliothèques, utiliser AVM de référence si faisable, consigner version, flags et coût. AV2 absent = NOT RUN ; ne pas remplacer silencieusement par AV1. Débit de fichier vidéo et débit utile de données sont deux grandeurs différentes. Test de contrôle à budget vidéo égal puis à budget optique égal. L'export vidéo facultatif utilise un fichier local ; pas de service de streaming réseau. Le RX replay doit pouvoir rejoindre au milieu, à condition que le lecteur fournisse des frames décodées, et ne jamais dépendre du premier GOP pour le protocole optique.

### 9.2 Co-conception transformée et réception

Évaluer les bases à nombre de pixels, fréquence, plage de luminance linéaire et budget FEC égaux. Le canal blur/ISP/codec rend les coefficients non orthogonaux ; mesurer la matrice de fuite inter-voies sur pilotes, faire une égalisation régularisée si gain, limiter amplification du bruit. Respecter plage [0,1] après synthèse, préserver B sous couches actives. Comparer taux d'erreurs par voie et information fiable, pas la seule énergie des coefficients. Pour R3 temporel, utiliser les timestamps locaux et frontières estimées ; pas d'hypothèse caméra et écran phase-lock. Tester lecture par exposition intégrée et rolling shutter, pas seulement instantanée. Le moteur R4 maximise débit utile sous coûts CPU, thermique, IO, latence et confort ; normaliser les unités et fixer poids/contraintes, mesurer les gains réels. Pas d'IA obligatoire en runtime.

## 10. R12 PHOTON-WEAR — lunettes et caméras portées

### 10.1 Une cible stratégique, pas une promesse de compatibilité

Les lunettes Meta disposent d'un Device Access Toolkit pour applications mobiles et d'exemples CameraAccess [V3-S8/S9]. Android XR documente des permissions de caméra spécifiques au dispositif projeté [V3-S10]. La présence d'un SDK ne garantit ni RAW, ni contrôle manuel, ni débit, ni autonomie hors ligne, ni accès sur tous les modèles. Examiner les versions, les capacités et les conditions réelles d'utilisation. Ne pas inventer de noms de méthodes, de résolutions ou de fréquences.

Trois classes de réception : A — caméra directement accessible (smartphone, webcam ou lunettes autonomes) ; B — caméra de lunettes reliée à un appareil compagnon par un SDK fabricant ; C — vidéo locale enregistrée, déjà compressée. La classe A et le replay C local respectent le mode strict hors ligne. La classe B peut nécessiter un lien interne au récepteur (lunettes -> téléphone), permissions et appairage, voire services fabricant. Ce lien n'est PAS un retour vers le TX mais peut violer la contrainte plus forte « aucune radio / aucun réseau » de V1. Par défaut, le build strict Android n'intègre pas cette dépendance, ne demande pas INTERNET et ne comporte aucun transport réseau. Un adaptateur compagnon éventuel est un build expérimental séparé, clairement étiqueté, jamais requis, soumis à validation explicite du porteur. Aucun SDK ne doit envoyer le contenu, le progrès, les paramètres d'acquisition ou les acquittements au PC émetteur ; aucune API de feedback entre émetteur et récepteur. Si les lunettes ne fonctionnent que via service distant ou si les frames sont inaccessibles, classer non compatibles avec le profil strict. Ne pas contourner les permissions ou les restrictions du fabricant.

### 10.2 Interface commune à intégrer dès M2

Définir un contrat d'acquisition indépendant des SDKs. Les structures suivantes sont des contrats internes, pas des API fabricant :

```rust
struct FrameMeta {
    seq: u64, timestamp_ns: u64, // horloge monotone de cette source
    width: u32, height: u32, row_stride: u32, pixel_stride: u32,
    rotation_deg: u16, mirror: bool,
    exposure_ns: Option<u64>, readout_skew_ns: Option<u64>,
    iso: Option<u32>, lens_position: Option<f32>,
    source_kind: SourceKind, range: SampleRange,
    bit_depth: u8, codec_hint: Option<CodecKind>,
    // crop, transform, clock_id et métadonnées optionnelles dans l'ABI versionnée
}
trait FrameSource {
    fn capabilities(&self) -> Capabilities;
    fn start(&mut self, config: CaptureConfig) -> Result<ActualConfig, Error>;
    fn next_frame(&mut self) -> Result<FrameLease, Error>;
    fn stop(&mut self);
}
```

FrameLease doit expliciter propriété, durée de vie et fermeture des buffers ; pas de pointeur survivant à un Image.close(). Valider dimensions, strides et multiplication des longueurs avec checked arithmetic. Horloges jamais comparées entre appareils sans mapping local ; timestamps inconnus ne deviennent pas 0 comme s'ils étaient mesurés. Utiliser Option ou état explicite lorsque métadonnée absente. Ne pas exiger une API de reconfiguration si SDK ne l'autorise pas : capabilities annonce ce qui est supporté, tout contrôle non disponible désactivé dans UI. Backpressure : queues bornées, drop contrôlé, traitement ROI en priorité, cadence mesurée plutôt que nominale. `Camera2Source`, `ReplaySource` et `FakeSource` (tests seulement) à livrer ; `WearableSource` expérimental avec SDK réellement disponible, `WebcamSource` futur. Le store et le journal utilisent manifest_id et symbole, jamais camera_id, donc changement de caméra transparent pour les données vérifiées.

### 10.3 Géométrie et mouvements de tête

Les lunettes observent souvent un écran plus petit dans le champ, sous perspective oblique, avec autofocus fixe, flou de mouvement et stabilisation numérique. Le canal est temporellement discontinu : la personne détourne le regard puis revient. Il ne faut pas dépendre du suivi permanent de l'écran.

- Acquisition rapide : détecteur multi-échelle des marqueurs robustes dans chaque nouvelle région ; homographie et contrôle de résidu ; réinitialisation à perte de confiance. Tracker par flot optique/points stables seulement sur marqueurs/pilotes persistants ; la charge utile change et ne doit pas servir aveuglément au tracking.
- Motion compensation : prédiction de pose via historique local, gyro/IMU si accessible et timestamps alignables. Le gyro n'est pas obligatoire. Tester estimation de pose ligne par ligne pour rolling shutter et perspective dynamique. Utiliser `SENSOR_ROLLING_SHUTTER_SKEW` seulement si fourni et interpréter selon version OS [V3-S11].
- L'écran ne remplit pas nécessairement la frame. Estimer pixels capturés par macro/sous-cellule, MTF et contraste par ROI ; désactiver détails non résolus. R12 ne suppose pas que le zoom numérique crée des pixels d'information.
- Traiter les tuiles valides malgré occultation, lunettes inclinées, reflets, flou et crops partiels. Réception à partir d'une portion de l'écran n'est pas garantie : scheduler doit disperser symboles et métadonnées entre régions, tester masque fixe 10/25/50 %. La région visible doit recevoir assez d'identités différentes au fil du temps ; éviter une affectation permanente d'un chunk à un emplacement.
- Relocaliser après interruption de 1 s, 30 s, 5 min, fermeture de l'application ou changement de source. Les paquets reçus avant perte de cadrage restent persistés. Ne pas fusionner LLR de symboles différents ni reconstituer des bits par interpolation non validée.

### 10.4 UX « Look & Receive »

UI smartphone : écran de visée existant, sélection caméra, mode Stable/Turbo, capteurs, FPS mesurés et couches, carte chunks, progression vérifiée, cache réutilisé et débit optique distincts. Pour lunettes avec écran : HUD minimal si SDK disponible, centrer l'écran, état de capture, pourcentage vérifié, débit moyen, pause et fin ; pas de simulation de rendu matériel. Pour lunettes sans écran : interaction locale via téléphone, retour haptique ou audio facultatif du récepteur uniquement (jamais canal vers TX). Session déclenchée et arrêtée explicitement par l'utilisateur, indicateur de caméra respecté, pas de capture permanente ou dissimulée. Ne jamais afficher une notification de « fichier reçu » avant SHA final. Aucun enregistrement de vidéo brute par défaut ; replay et diagnostics opt-in locaux, durée et stockage limités. Aucun usage de reconnaissance de personnes. Ne pas demander à l'utilisateur de fixer longtemps des images clignotantes ; afficher avertissement de scintillement, possibilité de détourner le regard, pauses, luminosité et mode stable.

### 10.5 Budget optique des lunettes

La grandeur pertinente est le nombre de pixels projetés de l'écran dans la frame, non les mégapixels photo. Estimation paramétrique : G = floor(W/p) × floor(H/p) × b × f_eff × eta / 8. W,H sont largeur/hauteur utiles rectifiées en pixels effectivement résolus, p nombre de pixels capturés par cellule, b bits moyens/cellule, f_eff observations utiles distinctes/s, eta efficacité totale. Ne pas multiplier séparément les voies si b les inclut déjà.

Exemples purement théoriques : écran projeté 640×360, p=4, b=1, f_eff=15, eta=0,5 -> 13,5 ko/s, soit ~20,6 h pour 1 Go ; 1280×720, p=4, b=2, f_eff=30, eta=0,6 -> 259,2 ko/s, ~64 min/Go ; 1920×1080, p=3, b=2, f_eff=60, eta=0,65 -> 2,2464 Mo/s, ~7,4 min/Go. Aucun de ces profils n'est un résultat matériel. Les paramètres sont interdépendants, et overhead, pertes, temps de présence devant l'écran, cadence réelle et chauffe réduisent souvent le débit. Calculer le débit mural en incluant les interruptions. Objectif lunettes initial : recevoir 1 Mio puis 100 Mio exacts sur un dispositif effectivement accessible ; viser les gigaoctets seulement après mesure soutenue. Le mode « regarder puis repartir » favorise la persistance, pas nécessairement un transfert Go instantané.

## 11. R13 PHOTON-OPT — co-optimisation mesurable

Axe de recherche fédérateur : construire une modulation à plusieurs résolutions, une politique d'émission aveugle multi-échelles et une stratégie de reconstruction qui maximisent ensemble l'information utile vérifiée pour un ensemble de récepteurs inconnus. Le TX peut choisir un profil local (écran et réglage utilisateur), pas un profil négocié. Une même séquence de frames doit fonctionner simultanément pour RX faible et fort. L'optimisation du TX se fait hors ligne à partir de traces de laboratoire, jamais en cours de session par feedback.

Modèle d'objectif : maximiser E[G_verified] et/ou minimiser p95 du temps de fin sur une distribution pré-définie de canaux et de connaissances initiales, sous contraintes de débit B minimum, plage dynamique, mémoire et énergie. `G_verified` est en octets/s ; éviter d'additionner des unités incompatibles sans normalisation. Exemple RX : score = (nouveaux octets utiles/s)/G_ref − lambda*(CPU_ms/s)/CPU_ref − mu*thermal_penalty − nu*IO_bytes/s/IO_ref, contraintes dures température/mémoire. Indicateur estimé distinct des octets vérifiés ; l'adaptation doit démontrer son gain sur le temps de fin effectif. Utiliser fenêtre glissante et hystérésis, exploration limitée, fallback stable.

Plan TX offline : grille de tailles de cellules, amplitudes Haar, voies, fréquences, budgets FEC et degrés de réparation ; mesurer frontière de Pareto (B, RX fort, tail, énergie). Comparer à binaire dense, PAM4, P0, P1 et meilleur concurrent exécuté sur matériel identique. Pour limiter le scintillement, équilibrer la luminance globale par époque quand possible, mesurer les variations locales, ne pas alterner plein écran noir/blanc, proposer arrêt immédiat. Un équilibre moyen ne prouve pas l'absence de risque lié aux motifs locaux. Ne pas promettre innocuité sans validation spécifique.

Hypothèses falsifiables : H1 multi-échelle améliore le débit agrégé sans dégrader B de >10 % ; H2 réparation locale/globale réduit p95 tail d'au moins 30 % à budget égal sans dégrader le temps total de >10 % ; H3 cache chaud réduit le temps de fin malgré catalogue et IO ; H4 FEC produit améliore la récupération sous pertes corrélées face à FEC 1D entrelacé ; H5 R12 récupère des informations utiles de séquences courtes et reprises sans perte des chunks ; H6 adaptation R4/R13 augmente le débit mural vérifié à coût thermique comparable ; H7 C supporte au moins une chaîne vidéo compressée réellement exécutée. Seuils provisoires, à pré-enregistrer avant les tests. Les gains sont à démontrer par ablation ; une variante perdante est conservée comme résultat négatif, pas activée par défaut.

## 12. Livraisons et arbitrages

M0 à M4 inchangés : cœur Rust, wire P0, RaptorQ, journal, simulateur, premier transfert Windows -> Android, comparaison P1. Ajouter FrameSource/replay dès M2 pour éviter la dette d'architecture. M5A : R1–R4, R2-Stripe ; M5B : R5/R6/R8/R9 au niveau logique, sans modifier le wire avant gains ; M5C : R11/R12 replay et tests vidéo, puis SDK wearable accessible ; M5D : R7/R10 et R13 si ressources, jamais bloquants. M6 : 1 Gio physique smartphone, reprise et récepteurs hétérogènes, tests 1/100 Mio lunettes si accès ; M7 : endurance 10 Gio si faisable, 100 Gio logique, documentation et matrice de compatibilité. Ne pas confondre « laboratoire validé » et « profil produit qualifié ».

Priorités : (P0) transfert réel stable, B autonome, reprise et zéro retour ; (P1) abstraction acquisition, R1/R2, CAS fiable, benchmark compression et optimisation du débit ; (P2) R6 produit, FastCDC, delta, lunettes via SDK, preuve hiérarchique ; (P3) KZG/CMT complet et optimisation 3D avancée. Réévaluer selon les mesures. Les nouveaux modules ne justifient pas de différer le premier APK et EXE.

## 13. Antériorités et sources supplémentaires

Sources ciblées consultées le 02/12/2026. Vérification des pages/normes et résumés publics ; ne pas prétendre avoir analysé tous les articles, revendications ou SDK matériels. Voir R&D V2 pour les références optiques. L'agent construit un claim chart pour les mécanismes exacts et journal daté des expériences ; aucune affirmation de brevetabilité ni de liberté d'exploitation.

- [V3-S1] Celestia, documentation DA, Reed-Solomon 2D et Namespaced Merkle trees : https://docs.celestia.org/learn/celestia-101/data-availability/
- [V3-S2] Yu et al., Coded Merkle Tree, arXiv:1910.01247 : https://arxiv.org/abs/1910.01247
- [V3-S3] Kadhe et al., Secure Fountain (SeF), arXiv:1906.12140 : https://arxiv.org/abs/1906.12140
- [V3-S4] Xia et al., FastCDC, USENIX ATC 2016 : https://www.usenix.org/conference/atc16/technical-sessions/presentation/xia
- [V3-S5] Ethereum EIP-7594 PeerDAS : https://eips.ethereum.org/EIPS/eip-7594
- [V3-S6] AOMedia AV2 specification 1.0.0, 28/05/2026 : https://av2.aomedia.org/v1.0.0/index.html ; https://av2.aomedia.org/
- [V3-S7] AOMedia annonce AV2 09/06/2026 : https://aomedia.org/press%20releases/Alliance-for-Open-Media-Releases-AV2-Codec/
- [V3-S8] Meta Wearables Device Access Toolkit : https://developers.meta.com/wearables/device-access-toolkit/ ; FAQ https://developers.meta.com/wearables/faq/
- [V3-S9] SDK Android et CameraAccess : https://github.com/meta/meta-wearables-dat-android ; https://github.com/meta/meta-wearables-dat-android/blob/main/samples/CameraAccess/README.md
- [V3-S10] Android XR permissions caméra lunettes : https://developer.android.com/develop/xr/jetpack-xr-sdk/request-hardware-permissions
- [V3-S11] Camera2 CaptureResult : https://developer.android.com/reference/android/hardware/camera2/CaptureResult
- [V3-S12] IPFS content addressing (référence à approfondir) : https://docs.ipfs.tech/concepts/content-addressing/
- [V3-S13] Solana/Agave shreds (code à examiner, non requis) : https://github.com/anza-xyz/agave
- [V3-S14] BIP152 compact blocks / BIP330 reconciliation (à comparer, retour incompatible) : https://github.com/bitcoin/bips/blob/master/bip-0152.mediawiki ; https://github.com/bitcoin/bips/blob/master/bip-0330.mediawiki

## 14. Limites et décisions ouvertes

R5–R13 ne constituent pas une implémentation complète ni une innovation démontrée. D1, XOR tensoriel et budgets de départ sont des choix d'ingénierie proposés ; le format D1 n'est pas encore sur fil. Les preuves positionnelles V1, l'authentification des équations globales et l'amortissement du catalogue sont des difficultés explicites. Le codec AV2 ne garantit pas la conservation de données ; son support matériel varie. Le mode wearable strict et le mode compagnon doivent être distingués, la seconde option nécessitant accord du porteur. Aucun appareil ou SDK n'a été testé lors de la rédaction. La première livraison doit rester utilisable sans AV2, sans blockchain et sans lunettes. Les résultats d'oracles sont mathématiques/logiques, pas des benchmarks physiques. Les noms PHOTON-* sont des noms internes, non des marques vérifiées.
