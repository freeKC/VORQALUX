# VORQALUX — socle de référence
## Dossier de conception et spécification de développement
**Data travels as light.** | Socle 0.1 conservé dans le kit 0.2 | Projet R&D, non validé physiquement

**Priorité documentaire (02/12/2026)** : RECHERCHE_V2.md remplace la feuille de route et les propositions expérimentales de réparation inter-blocs de ce socle. Le fil P0/V1 et les fixtures restent inchangés. Lire les deux documents intégralement avant de coder.

> Mission : transférer des fichiers arbitrairement volumineux par un écran et une caméra ordinaires, sans réseau ni canal retour, à plusieurs débits simultanés, avec reprise persistante. Première cible : PC portable vers smartphone Android. Ce document est la source de vérité pour l'agent de développement. Les termes DOIT, DEVRAIT et PEUT distinguent obligation, préférence et option. Les profils expérimentaux ne sont pas des promesses de performance.

## 1. Vision et périmètre

Un écran devient un émetteur matriciel optique ; la caméra devient un récepteur parallèle. Les symboles de plusieurs couches spatiales et temporelles contribuent à un objet unique. Une caméra ne lisant que la couche fondamentale doit pouvoir finir le fichier, aussi lentement que nécessaire ; une meilleure caméra additionne les contributions des couches fines. Aucun destinataire n'est connu de l'émetteur. Chaque diffusion continue jusqu'à arrêt explicite local, même après réception complète par un tiers. Un récepteur peut entrer, sortir, s'éteindre, revenir ou reprendre devant un autre écran diffusant le même manifeste. Le système est visible, explicite et déclenché par l'utilisateur.

### 1.1 Contraintes absolues
- Canal unique : photons de l'écran vers la caméra. Aucun ACK, NACK, QR de retour, Bluetooth, Wi-Fi, audio, USB de données ou service distant. Les deux programmes fonctionnent hors ligne ; Android ne demande pas INTERNET. Aucun protocole réseau caché. Les câbles éventuels servent uniquement à l'alimentation ou au développement, jamais à transférer les fichiers d'une session.
- Toute couche porte une couverture complète des blocs sur la durée, indépendamment des autres. Pas de partition exclusive du fichier par qualité. Toute capture valide apporte des symboles adressés ; aucune dépendance au premier frame.
- Taille sur fil en u64, offsets 64 bits, stockage par blocs et RAM bornée. Pas de fichier intégral en RAM. Reprise après crash et fermeture des deux applications. Les limites pratiques (espace libre, température, écran, temps) sont visibles.
- Aucun fichier final n'est publié avant vérification SHA-256 intégrale et preuves de chunks. Le nom reçu n'est jamais un chemin. Aucune exécution automatique de contenu reçu.
- Compatibilité signifie négociation locale avec le matériel, non garantie de lecture sur tout appareil : certains écrans/capteurs sont physiquement incompatibles. Pas de prétention à une universalité absolue.

### 1.2 Première livraison et hors périmètre
V0 : logiciel PC Windows 10/11 x64 (choix initial révisable), Android API 26+ arm64, un fichier par diffusion, écran SDR, gris, 60 Hz nominal, support de la caméra arrière. D'autres plateformes, webcam vers smartphone, export vidéo, dossiers, couleur, 120/240 Hz et multi-écrans suivent sans changer le format de contenu. Pas de cloud, de compte, de publicité, ni d'IA nécessaire en production. L'agent utilise les outils qu'il possède ; le nom de modèle demandé par le porteur ne constitue pas un prérequis technique.

### 1.3 Definition of done
Un utilisateur dépose un fichier sur le PC, accepte le passage plein écran, lance Receiver, cadre l'écran, lit le nom/la taille et confirme la destination. Progression par chunks, débit réel, indication de qualité des couches. Il quitte la pièce, ferme l'application, revient et reprend sans perdre les chunks validés. Fichier final identique octet pour octet ; aucun octet n'a transité autrement. Un test de 1 Gio réel est obligatoire avant d'annoncer le support pratique des gigaoctets ; 10 Gio est une cible de qualification longue. Un succès sur fichier simulé n'est pas un benchmark optique.

## 2. Architecture et découpage du dépôt

```
vorqalux/
  Cargo.toml / Cargo.lock
  crates/wire/           # manifeste, paquet, CRC, RS, validation
  crates/content/        # Merkle, streaming, identité, preuves
  crates/fountain/       # RaptorQ et interfaces de réparation
  crates/scheduler/      # carrousel, états locaux, ESI
  crates/phy/            # géométrie, modulation, calibrage, démodulation
  crates/receiver/       # assemblage, journal, métriques
  crates/ffi/            # API C/JNI stable, erreurs et ownership
  apps/desktop/          # Rust + wgpu/winit + interface egui
  apps/android/          # Kotlin, Compose, Camera2, JNI/NDK
  tools/sim/             # Python, NumPy, OpenCV, référence indépendante
  tools/bench/           # CLI encode/decode, corpus, traces
  specs/ fixtures/ tests/ docs/ licenses/
```

Choix : Rust partagé pour parsing, FEC, état, calcul ; Python pour oracle indépendant et canal simulé ; Kotlin pour Camera2 et UI Android ; rendu wgpu direct avec VSync et texture nearest-neighbor. Utiliser OpenCV en prototype pour ArUco/homographie, puis mesurer son coût. Ne pas réinventer SHA-256, CRC32C, Reed-Solomon, RaptorQ. Examiner licence, sécurité, interopérabilité et support Android des dépendances ; épingler versions et checksums au moment du build. RaptorQ RFC 6330 ; une implémentation Rust existante peut être utilisée après test de conformité. Pas d'hypothèse sur l'API exacte d'une crate sans inspection. Isoler les interfaces pour remplacer les dépendances.

Pipeline TX : fichier immuable -> hachage/Merkle -> record de bloc -> symboles sources/réparation -> micro-paquets -> RS -> coefficients optiques -> rendu écran. Pipeline RX : Camera2 -> luma horodatée -> localisation -> correction géométrique/photométrique -> coefficients et fiabilité -> RS/CRC -> fragments -> RaptorQ -> preuve Merkle -> stockage -> SHA final. Aucun module ne doit exiger une réponse du destinataire.

## 3. Modèle de canal et optimisation

Pour un pixel du capteur, y = Q(g( intégrale d'exposition de [PSF * L(H(x,y),t) + A(x,y,t)] ) + n). H est l'homographie, PSF le flou, A la lumière ambiante/reflets, g la réponse non linéaire du couple écran-capteur, Q la quantification. Rolling shutter : l'instant de l'intégrale dépend de la ligne. Le gamma, la saturation, le moiré, le PWM, la compression vidéo, les auto-réglages, le bruit et les mouvements sont des erreurs distinctes. Le gris d'un écran émissif est moins sensible aux dominantes qu'une palette imprimée mais n'est pas invariant aux reflets et à l'ISP. Le contraste local, la MTF et la probabilité de décodage sont plus pertinents que les mégapixels marketing.

Objectif d'optimisation : maximiser les octets uniques utiles par seconde et par watt, en incluant le temps de préparation, le tail et les vérifications. Le débit brut n'est jamais confondu avec le débit utile. Sans retour, TX ajuste seulement ses propres capacités et ses paramètres locaux ; RX choisit seul ses modes/couches et réglages, jamais TX en fonction de RX. Les données fines doivent être réellement additives, pas simplement une réplique visuelle. Toute modification expérimentale doit conserver une base autonome et être mesurée face à une matrice binaire simple.

## 4. Couche physique P0 : profil de référence implémentable

### 4.1 Géométrie canonique
P0, version 1 : grille logique de 208 x 112 macro-cellules, chacune divisée en 2 x 2 sous-cellules. Zone de données : 6 colonnes x 3 rangées de tuiles 32 x 32 macro-cellules ; origine (8,8), donc emprise 192 x 96. Coordonnées (x,y) origine haut gauche, parcours ligne-major. Chaque tuile a une bordure de 2 macro-cellules, intérieur x,y locaux de 2 à 29 inclus (28 x 28 = 784 positions). Les 768 premières positions intérieures contiennent 96 octets RS en ordre MSB-first. Les 16 dernières sont pilotes fixes. Une tuile peut porter un paquet indépendant dans chacune des 4 voies B,H,V,D ; pas de CRC global de frame.

Canvas rendu à échelle entière de sous-cellule (416 x 224 unités), centré, fond extérieur gris neutre ; ne pas étirer, antialiaser ou interpoler. Si écran 1920 x 1080 : facteur 4, zone 1664 x 896, une macro-cellule = 8 pixels. À résolution moindre, le même profil peut être physiquement trop dense ; prévoir P0-S après MVP (3 x 2 tuiles, même géométrie locale, identifiants distincts) et détecter via disposition des marqueurs. Jamais de changement de profil en cours de session dans V0.

4 marqueurs ArUco OpenCV DICT_4X4_50 IDs 0,1,2,3 (haut gauche, haut droit, bas droit, bas gauche). Chaque marqueur 6 x 6 macro-cellules avec borderBits=1, entouré de blanc sur 1 macro-cellule. Origines des marqueurs noirs : (1,1), (201,1), (201,105), (1,105). Leurs coins définissent l'homographie ; consigner l'ordre de coins OpenCV. Fond marge 0,5. Étalons linéaires 0,05,0,20,0,35,0,50,0,65,0,80,0,95, répétés en haut et en bas, rectangles de 8 x 4 macro-cellules à x=48+16*i, y=2 et y=106. Bordure tuile : anneau externe (x/y=0 ou 31) à 0,5 ; anneau interne (x/y=1 ou 30, hors externe) damier 0,25/0,75 selon parité x+y. Marqueurs et bordures n'ont pas de détails modulés. Pilotes intérieurs j=0..15 : bit B=j&1, H=(j>>1)&1, V=(j>>2)&1, D=(j>>3)&1. Toutes ces coordonnées sont normatives P0.

### 4.2 Haar discret à moyenne préservée
Pour chaque macro-cellule, B=0,30 si bit 0, 0,70 si bit 1. h,v,d = a*(2b-1), amplitude a=0,055, avec b dans {0,1}. Si une voie est désactivée, coefficient = 0. Sous-cellules linéaires :

```
p00 = B + h + v + d     p01 = B - h + v - d
p10 = B + h - v - d     p11 = B - h - v + d
B = (p00+p01+p10+p11)/4
h = (p00-p01+p10-p11)/4
v = (p00+p01-p10-p11)/4
d = (p00-p01-p10+p11)/4
```

La moyenne B est indépendante de h,v,d. Luminances comprises entre 0,135 et 0,865, sans clipping. Le bit B est lu par la moyenne de la macro-cellule, les détails par le signe des coefficients. Rendu en lumière linéaire, conversion sRGB standard une seule fois (texture ou shader, jamais double gamma). Mesurer réellement la LUT écran ; au récepteur ajuster une LUT monotone inverse avec étalons et interpoler spatialement. La moyenne n'est conservée qu'en domaine linéaire et avec intégration suffisamment régulière ; tester le décalage d'échantillonnage, le gamma, les reflets. En cas de manque de contraste sur détails, les ignorer. Les 16 pilotes servent à estimer seuils, bruit et couplage des voies ; on ne suppose pas leur orthogonalité après canal physique. Estimer la matrice de mélange des coefficients par régression ridge, puis inversion régularisée si conditionnement acceptable. Sinon B seul. Les premières fixtures vérifient l'inverse mathématique, pas l'optique.

Extension P1 : pyramide récursive 2x2 -> 4x4 -> 8x8, amplitudes a_k avec somme des amplitudes par pixel < marge autour de B. Des coefficients à moyenne nulle transportent des bits indépendants ; jamais de clipping. Comparer Haar à motifs équilibrés, DCT/OFDM avec maîtrise de PAPR, PAM4 avec Gray code, et canaux couleur. Ne pas empiler toutes les couches avant mesure du SNR/MTF. Une structure récursive n'est pas une fractale au sens mathématique strict ; le terme « fractal » désigne ici la hiérarchie auto-similaire de modulation.

### 4.3 Horloges imbriquées, sans synchronisation commune
À 60 Hz : B tenu 6 rafraîchissements (10 symboles/s par tuile), H,V,D tenus 3 rafraîchissements (20/s). Variante expérimentale 15/30 sur 60 Hz, puis 30/60 sur 120 Hz. Les motifs de détail sont à moyenne spatiale nulle durant toute leur vie. Ne pas alterner plein écran noir/blanc. Répartir les transitions et maintenir statistiquement la luminance globale. VSync ; compteur de présentations réellement affichées, pas un timer JS ; si cadence manquée, ne pas sauter de paquets déjà préparés, prolonger un état. En P0, le RX n'a pas besoin de connaître la phase : chaque paquet RS+CRC est autonome. Des captures mixtes peuvent être perdues par tuile/voie sans perdre les autres.

P2 : pilotes temporels locaux en code Gray sur bordures, estimation t(y)=t0+y*readout/H, segmentation des lignes par epoch et reconstruction de fragments avec effacements RS. Ne jamais supposer que le rolling shutter double la capacité ; mesurer lignes mélangées, temps d'exposition, scanout et répétition. Les profils P1/P2 sont versionnés, séparés du P0. Expérimenter entrelacement des bits dans la tuile contre la perte de rangées, mais figer le mapping P0. P3 : fusion de probabilités entre captures du même paquet identifié, sans fusion aveugle entre états différents.

### 4.4 Décodage et adaptation locale
Détecter marqueurs à résolution réduite, affiner coins sur luma pleine résolution ; vérifier convexité et résidu reprojection. Suivre par flux optique et redétecter périodiquement ou si résidu dérive. Échantillonner le centre des cellules par médiane/moyenne robuste, pas les bords. Respecter rowStride/pixelStride/crop/rotation de la caméra. Estimer LUT et variabilité par étalons + bordures/pilotes. Tester la voie B avant détails, puis chacune indépendamment. Les pilotes permettent estimation du SNR, taux de CRC et LLR (log vraisemblance). Pour P0 : décision dure et effacements RS des octets contenant bits trop incertains (seuil à optimiser sur corpus). Ne compter ni CRC en échec ni duplicata comme données acquises. P1 : LLR et LDPC standard, pas d'invention cryptographique/FEC opaque. Si l'écran disparaît : suspendre l'acquisition, garder le journal, réacquérir automatiquement.

### 4.5 Profil P1-Turbo : proposition concrète de deuxième étage

P1-Turbo conserve **strictement** les 18 tuiles P0, les marqueurs, les pilotes et les quatre voies B,H,V,D. Il subdivise chacun des quatre pixels logiques P0 en quatre nouveaux pixels (canvas 832 x 448), avec un deuxième étage Haar d'amplitude 0,025 par coefficient. Les valeurs restent entre 0,060 et 0,940 ; chaque groupe 2 x 2 conserve la moyenne de son parent, et chaque macro-cellule conserve B. Les 12 nouveaux coefficients binaires par macro-cellule forment trois voies supplémentaires H2,V2,D2, chacune utilisant quatre coefficients de même orientation, dans l'ordre quadrants 00,01,10,11. Pour chaque position intérieure parmi les 768 utiles, émettre quatre bits consécutifs de la voie correspondante. Une voie de deuxième étage dispose donc de 3072 bits = 384 octets par tuile. Les 16 pilotes restants réutilisent les signes des pilotes P0, décalés circulairement de q positions pour le quadrant q. Les bords/marqueurs sont non modulés. L'écran peut afficher ce profil avec 2 pixels par sous-cellule sur 1080p ; la caméra doit résoudre ces détails pour les lire. Les récepteurs P0 ignorent les détails supplémentaires ; mesurer cette compatibilité après LUT et flou réel.

Paquet bulk V2 (proposition normative P1 à tester avant gel) : 288 octets message séparés en deux blocs de 144 octets, chacun codé en RS(192,144) systématique raccourci de RS(255,207), mêmes GF et racines alpha^0..alpha^47. Concaténer les deux codewords dans cet ordre. En-tête 24 octets comme V1 sauf version=2, fragment offset 19=0, payload_len u16 big-endian offsets 20..21 =256 pour manifest/data, 0 pour idle, réservés 22..23=0. Payload complet offsets 24..279, CRC32C sur 0..279 à 280..283, padding zéro à 284..287. Manifest contient directement les 256 octets, data contient un symbole RaptorQ entier, idle tous zéros. Une voie fine émet ainsi un symbole complet par tuile, sans huit fragments. Même manifeste et même stockage que V1 ; l'assemblage RX est unifié. Les slots manifest restent 1/16, sans fragmentation. Pour éviter chevauchement ESI entre étages : dans P1, limiter les réparations P0 à 0x7fffff ; voies fines lane2=0..2, ESI=0x800000+(3*e+lane2)*R+j, retour à e=0 avant débordement ; les sources sont partagées. Chaque voie fine parcourt tous les blocs comme P0, offset initial floor((lane2+1)*C/4). Aucune dépendance au décodage de P0 pour le format bulk, hors localisation et estimation du signal. Le manifeste bulk a toujours les mêmes octets V1.

Cadence P1 initiale à 60 Hz : B 10 Hz, H/V/D 20 Hz, H2/V2/D2 20 Hz ; tenter 30 Hz pour étage 2 après caractérisation. À 20 Hz : 18*3*20*256=276480 octets/s bulk brut payload, plus 40320 octets/s P0, soit 316800 octets/s avant pertes et redondance. À 30 Hz : 455040 octets/s combinés. Ce ne sont pas des débits mesurés. Avec 120 Hz et caméra rapide, possibilité de doubler certaines cadences, sous contrainte d'exposition. Décodeur fine : estimer la moyenne et les quatre nouveaux coefficients par quadrant dans le domaine linéaire ; si la MTF/CRC est insuffisante, désactiver localement. Le premier étage doit continuer de fonctionner. Avant P1, tester les 16 états de chaque étage et ensembles aléatoires, CRC bulk, RS et coexistence P0 ; publier budget de contraste, BER, taux utile et benchmark. Si les détails 0,025 sont trop faibles, optimiser allocation d'amplitudes ou abandonner cet étage au profit d'une modulation plus efficace, sans présenter une promesse de performance comme un résultat.

## 5. Format binaire V1 : micro-paquet universel

Tous entiers multi-octets non signés big-endian. Les bits d'un octet sont émis MSB-first. Wire V1 = 60 octets message + 36 octets parité Reed-Solomon = 96 octets. RS systématique raccourci de RS(255,219), GF(256), polynôme primitif 0x11d, alpha=2, racines alpha^0..alpha^35, ordre coefficients haut degré d'abord, préfixer 159 zéros au message pour l'encodage long puis retirer ces zéros. Capacité théorique 2*erreurs+effacements <=36 ; CRC obligatoire après décodage.

| Offset | Taille | Champ / sens |
|---|---:|---|
| 0 | 2 | magic ASCII VQ (0x56 0x51) |
| 2 | 1 | version = 1 |
| 3 | 1 | type : 0 manifest, 1 data, 2 idle ; autres rejetés |
| 4 | 8 | manifest_tag = 8 premiers octets SHA-256(manifeste 256 octets) |
| 12 | 4 | block_id (0..C-1 pour data ; 0xffffffff manifest/idle) |
| 16 | 3 | ESI (0..0xffffff ; 0 pour manifest/idle) |
| 19 | 1 | fragment 0..7 (0 pour idle) |
| 20 | 1 | payload_len =32 pour manifest/data, 0 pour idle |
| 21 | 1 | flags =0 |
| 22 | 2 | réservé =0 |
| 24 | 32 | payload (zéros si idle) |
| 56 | 4 | CRC32C des octets 0..55, big-endian |

CRC32C Castagnoli réfléchi 0x82f63b78, init/xorout 0xffffffff, vecteur 123456789 -> e3069283. Manifest découpé en 8 fragments, data : symbole de 256 octets découpé en 8 fragments. Identité de fragment = (tag,type,block,ESI,fragment) ; voie, position, timestamp n'y participent pas. Toute copie du même fragment doit être identique ; en cas de conflit, mettre le symbole en quarantaine et attendre répétition, ne jamais accepter silencieusement le premier résultat. Tag n'est qu'un index court ; après manifeste validé, attacher les données à son hash complet et vérifier toutes preuves. Si deux manifestes différents partagent un tag, suspendre ces sessions (collision improbable mais traitée). Avant manifeste, tampon borné 4 Mio/30 s, sinon jeter. Parser refuse les versions, tailles, réserves et indices invalides avant allocation.

Important : la fragmentation coûte beaucoup de débit et huit fragments doivent être disponibles pour livrer un symbole. Le P0 est un profil d'interopérabilité conservateur. Ne pas présenter ses chiffres comme débit final. P1-Turbo (§4.5) porte des symboles entiers dans un format bulk V2 proposé, avec CRC indépendant ; des paquets plus longs sont une extension ultérieure. Alternative expérimentale : T=32 avec blocs plus petits ; mesurer l'overhead RaptorQ.

## 6. Manifeste, identité et preuves de chunks

Manifest V1 fixe 256 octets, répété sur chaque voie. Identifiant de contenu brut = SHA-256 du fichier ; manifest_id = SHA-256 des 256 octets ci-dessous, identifie aussi paramètres de codage et nom. La reprise V1 exige le même manifest_id ; deux sources ayant même fichier/nom/paramètres produisent exactement le même manifeste. Un manifeste n'est pas une preuve d'identité de l'émetteur ; l'authentification/signature et le chiffrement sont extensions facultatives. V1 données en clair, aucune promesse de confidentialité.

| Offset | Taille | Champ |
|---|---:|---|
| 0 | 8 | ASCII VORQALUX |
| 8 | 1 | version =1 |
| 9 | 1 | FEC =1 (RaptorQ) |
| 10 | 2 | réservé =0 |
| 12 | 8 | taille fichier S, octets |
| 20 | 4 | chunk_size =262144 (256 Kio) |
| 24 | 2 | T=256 (octets/symbole) |
| 26 | 4 | C=max(1,ceil(S/chunk_size)) |
| 30 | 32 | SHA-256 fichier exact |
| 62 | 32 | racine Merkle VQ |
| 94 | 2 | N longueur nom UTF-8 en octets, 0..128 |
| 96 | 128 | nom NFC UTF-8, complété de zéros |
| 224 | 32 | réservé =0 |

Limite protocole V1 : C <= 0xfffffffe (block réservé), S <= Cmax*chunk_size, environ 1 Pio ; limite produit initiale configurable 100 Gio, selon espace réellement disponible. Les calculs utilisent checked arithmetic. Le fichier vide a C=1, taille valide zéro et un bloc vérifiable. Les fichiers sources doivent rester inchangés entre scan et émission ; garder handle en lecture, vérifier identité/taille/mtime, revalider hash du chunk lu ou faire snapshot local, arrêter et signaler toute divergence.

Merkle propre à VQ (inspiré de BEP52 mais non compatible). d=ceil(log2(C)), arbre complet 2^d feuilles. Pour i<C : leaf_i=SHA256(0x00 || u32(i) || u32(longueur réelle) || données exactes). Pour i>=C : leaf_i=SHA256(0x02 || u32(i)). Parent=SHA256(0x01 || gauche || droite). Preuve = d hashes frères du bas vers la racine ; ordre gauche/droite déterminé par les bits de i, bit faible en premier. Pour C=1 preuve vide. Record de bloc = données réelles + zéros jusqu'à 262144 + preuve (32*d) ; longueur F identique pour tous les blocs, y compris dernier. K=ceil(F/256). Padding RaptorQ final à zéro. Le RX vérifie preuve, longueur et zéros avant commit ; il écrit uniquement les octets réels. Aucun tableau géant de hashes n'est requis au RX. Pour 10 Gio : 40960 chunks, d=16, preuve 512 octets par chunk (0,195 %). Le TX peut construire l'arbre sur disque ou mémoire bornée (2*C hashes, avec padding), conserver proofs en cache borné.

## 7. RaptorQ et diffusion sans retour

Chaque record est un objet RaptorQ RFC 6330 indépendant avec F ci-dessus, T=256, Z=1, N=1, Al=4 (F/T aligné). SBN=0, ESI entier 24 bits sur le fil. Vérifier la configuration exacte de l'implémentation contre RFC ; ne pas confondre K avec K' étendu interne. Si library API attend OTI, construire ces paramètres explicitement, rejeter autre mapping. ESI 0..K-1 systématiques ; ESI >=K réparation. Ne pas affirmer que K symboles quelconques suffisent toujours ; essayer à K, puis avec symboles supplémentaires selon résultats. Les données sont vérifiées par Merkle, même si FEC annonce succès. Conserver les symboles non corrompus pour retenter ou remettre en quarantaine en cas d'échec. Pas de réencodage maison appelé RaptorQ.

### 7.1 Carrousel indépendant par voie
Quatre voies B,H,V,D avec index lane=0,1,2,3. Chaque voie diffuse son propre cycle de tous les blocs. Pour réduire le chevauchement initial, offset de départ floor(lane*C/4) ; ordre bloc_i=(offset+i) mod C. Variante mesurée : permutation affine bijective a*i+b mod C avec gcd(a,C)=1, seed manifeste, pas de tirage indépendant avec remise. Une voie visite un bloc, émet K sources puis R=ceil(K/4) réparations, avant le suivant. Le code de référence doit implémenter l'ordre exact P0, puis expérimenter. Les 8 fragments d'un symbole se suivent dans le flux de cette voie, répartis en ordre tuile ligne-major. Un paquet sur 16 (compteur indépendant de chaque voie, slot 0 mod 16) est réservé au manifeste ; index fragment manifest = floor(slot/16) mod 8. Interruption de la séquence de données par ces slots sans sauter de fragment. Toute voie transmet donc intégralement le manifeste régulièrement. Pour base 18 tuiles à 10Hz, 8 fragments manifeste en moins d'une seconde en conditions sans pertes ; acquisition réelle à mesurer.

ESI réparation par visite de bloc e>=0 : K + (4*e+lane)*R+j, j=0..R-1. Les ESI distincts entre voies et visites évitent des doublons de réparation au sein d'un même émetteur. Quand prochain intervalle dépasserait 0xffffff, revenir à e=0 pour cette voie à la frontière de cycle ; répéter demeure sûr, mais n'est plus innovant. Les sources sont identiques entre voies/émetteurs ; le RX déduplique. Sauvegarder e, position bloc, ESI, fragment au TX ; reprise peut rejouer une partie sans casser le protocole. Différents émetteurs peuvent utiliser des offsets d'époque de réparation locaux aléatoires dans domaine autorisé, collision acceptable (déduplication). Le protocole ne garantit pas de nouvelles équations illimitées avec ESI fini. B et détails transportent des contributions communes et distinctes, pas des morceaux exclusifs. Pour C très petit, les voies peuvent se chevaucher ; adapter le scheduler en phase expérimentale, sans casser la couverture indépendante.

### 7.2 Fin de transfert et absence d'ACK
Un carrousel naïf est pénalisé par les derniers blocs : après une absence, attendre une revisite peut prendre autant qu'un cycle complet. Aucune solution sans feedback ne garantit qu'un symbole est utile à tous les récepteurs ni une durée de fin bornée sous pertes arbitraires. La V1 doit mesurer cette pénalité, pas la masquer. Une session partielle reste valable indéfiniment, tant que les mêmes données sont diffusées. Le RX ne transmet rien même à 100 %.

R&D P4 : comparer carrousel source+réparation, mélange de fenêtres (8,32,128 blocs), et réparation globale parcimonieuse. Pour un code extérieur, combiner des symboles alignés d'un nombre borné de records/chunks avec XOR ; un chunk connu annule sa contribution, les équations restantes alimentent peeling/solveur sparse. Concevoir mapping déterministe (seed, indices, offsets, coefficients) et type de paquet v2 ; limiter accès disque et amplification CPU. Des symboles externes peuvent réparer des trous de plusieurs blocs, mais n'ont pas de garantie de rang ; valider sur traces adverses et vérifier chaque Merkle. Budget hypothétique 60 % sources, 30 % réparations locales, 10 % globales ; comparer et conserver seulement si p95 du tail baisse à débit médian comparable. Le cœur P0 ne dépend PAS de cette recherche. Multi-écrans : même manifeste, ESI distincts, sources vérifiées ; aucun réseau entre appareils nécessaire. Un futur relais peut émettre les chunks déjà validés, sans requête du RX ; nécessite un scheduler de couverture partielle signalé explicitement, hors V1.

## 8. Récepteur persistant et intégrité

Stockage local : répertoire privé par manifest_id complet, manifest.bin, metadata SQLite WAL, file.part à accès aléatoire (64 bits), journal fragments/symboles append-only ou fichiers segmentés. Clé symboles (block_id,esi), fragments (block_id,esi,frag), index de offsets. Aucun gros BLOB SQLite par fichier. Transaction : append données + checksum local, fsync par lots bornés (ex. 1 s), commit index avec longueur durable ; au redémarrage tronquer suffixe non indexé et invalider entrées incomplètes. Le journal est compacté par bloc dès commit vérifié. Réserver disque selon S + budget de fragments/FEC + marge ; si insuffisant, suspendre avec notification locale. Le journal peut grossir fortement en cas de pertes ; fixer un plafond de 1,5*S+64 Mio pour données temporaires en plus du fichier partiel, signaler si atteint, supprimer seulement duplicata et réparation excédentaire des blocs vérifiés. Ne jamais évincer silencieusement des fragments utiles sans compteur. Le plafond est un choix produit à tester.

Mémoire : LRU de 4 à 8 décodeurs actifs, états reconstruits à partir du journal si évincés ; max 256 Mio RSS cible sur Android milieu de gamme, buffers réutilisés et files bornées. Ne pas garder le RaptorQ de milliers de blocs en RAM. Planifier decodeur lorsque >=K symboles complets et nouveaux symboles depuis tentative ; concurrence bornée à 2 jobs initialement. Lorsque preuve valide, écrire les données au bon offset, flush/fsync, enregistrer chunk VERIFIED transactionnellement ensuite seulement ; après crash une écriture sans commit est revérifiable. Stocker preuve jusqu'à finalisation et réévaluer les commits si journal incohérent. Progression = somme octets exacts des chunks vérifiés / S, jamais nombre de frames. Pour fichier vide, 100 % seulement après preuve et SHA. Le statut PARTIAL reflète fragments persistés ; VERIFIED seulement après Merkle. Fin : hacher file.part en streaming, comparer hash, publier avec nom sécurisé via SAF Android, conserver part jusqu'à copie vérifiée ; aucune écriture arbitraire hors destination. SAF peut imposer copie et espace double ; gérer explicitement. Les fichiers non vérifiés ne sont jamais ouverts automatiquement.

### 8.1 État et métriques
États globaux : SEARCHING -> MANIFEST_PENDING -> AWAIT_CONFIRMATION -> RECEIVING -> FINAL_VERIFY -> COMPLETE ; PAUSED/LOST/LOW_STORAGE/THERMAL/ERROR sont récupérables selon cause. Chunks : MISSING, PARTIAL, DECODING, VERIFIED, QUARANTINED. Duplicata d'ESI et fragments comptés séparément. Capture FPS réels, présentation nominale si connue, tiles tentées, paquets CRC OK, bits/cellule par voie, RS corrections/effacements, SNR, erreurs, backlog, température, perte de frame, débit brut, nouveaux octets fragments/s, nouveaux symboles/s et débit vérifié/s (moyenne 5 s et cumul). Débit utile final = S/temps actif et S/temps mur ; affichage instantané peut être en dents de scie à cause de commits par chunks. ETA = estimation glissante de progrès vérifié, afficher « indéterminée » si tail ou débit nul ; jamais temps garanti.

## 9. Application PC : Transmitter

UI sombre, trois zones : dropzone fichier / choisir ; préparation (taille, nom, SHA, scan Merkle avec progression et annulation) ; diffusion (plein écran, profil, fréquence mesurée, cycle et bloc courant, débit émis théorique, temps écoulé, espace cache). Bouton démarrer, pause locale, reprendre, arrêter/Échap. Ne jamais afficher « reçu » ou un pourcentage RX : émetteur aveugle. Préparer en thread de fond, fenêtre responsive ; vérifier fichier immutable. Rendu plein écran sur écran choisi, résolution native, SDR, désactiver économie écran via API autorisée pendant diffusion, restaurer à la sortie. Cacher UI dans la zone optique ; une touche Esc arrête ou sort du plein écran ; aucune superposition sur motifs. Option de luminosité à l'utilisateur, pas de flash en plein écran. Précharger 2 à 4 états maximum, texture R8 ou RGBA, nearest-neighbor, double buffer, VSync. Horodatage réel de présentation si API le permet ; sinon mesurer cadence de soumission et indiquer distinction. Si rafraîchissement variable ou HDR, avertir et proposer mode fixe SDR. Ne jamais allouer une vidéo de plusieurs Go pour diffuser ; générer à la volée. Conserver settings/manifest/scheduler localement. Pas de sockets, aucune télémétrie réseau. CLI en plus de GUI : `vorqalux send FILE --profile p0 --display 0`, `inspect FILE`, `export-frames --count N`, `bench`; usage réel documenté et tests de commande.

## 10. Application Android : Receiver

UI Compose : page accueil (Scanner, Reprendre sessions, Réglages, Diagnostics), écran capture avec preview et quadrilatère de l'écran détecté, indicateur d'alignement/contraste, nom + taille après manifeste, confirmation locale et espace requis, barre de progression octets vérifiés, carte de chunks (vert vérifié, ambre partiel, gris manquant, rouge quarantaine), débit utile instantané et moyen, temps actif, nombre de chunks, couches B/H/V/D actives, FPS réels, bouton Pause/Reprendre. Une carte agrège plusieurs chunks quand C grand (max 512 cellules UI). UI 4-10 Hz, pas un redraw par frame. Une session interrompue est listée avec état persistant, destination et date. À fin, afficher SHA et option d'enregistrement via SAF. Pas d'envoi de donnée de qualité ou état vers TX.

### 10.1 Camera2 : exploiter le matériel réellement disponible
Lister camera IDs, privilégier objectif arrière principal et capacités concrètes. Interroger CameraCharacteristics, SCALER_STREAM_CONFIGURATION_MAP, YUV_420_888 tailles + getOutputMinFrameDuration, CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES, MANUAL_SENSOR, SENSOR_INFO_EXPOSURE_TIME_RANGE, SENSOR_INFO_SENSITIVITY_RANGE, SENSOR_INFO_MAX_FRAME_DURATION, LENS_INFO_MINIMUM_FOCUS_DISTANCE, AVAILABLE_REQUEST_KEYS, capacités high speed et thermal status. Ne pas présumer 4K60 YUV ou RAW accessible. Construire candidates 720p30,1080p30,1080p60,4K30,4K60 seulement si combinaison supportée. Tester session réelle et FPS mesurés. Une session constrained high-speed >=120 fps peut imposer surfaces preview/encodeur et contrôles automatiques ; ne pas supposer ImageReader YUV ni manuel. Chemin SurfaceTexture/GPU à évaluer séparément ; fallback session normale. Les mégapixels photo n'indiquent pas la résolution vidéo utile.

Démarrer auto exposition/AF/AWB, attendre convergence ; si supporté, lock AE/AWB, verrouiller focus ou ajuster distance via AF OFF. Passer manuel uniquement après mesure : CONTROL_AE_MODE OFF, SENSOR_EXPOSURE_TIME, SENSOR_SENSITIVITY, SENSOR_FRAME_DURATION (cohérent avec cadence et readout). Reprendre valeurs effectives CaptureResult, pas celles simplement demandées. Candidats exposition 1/60,1/120,1/240,1/480 s si plage valide ; choisir meilleur compromis mix temporel/bruit/PWM, ISO le plus bas compatible avec contraste. Désactiver stabilisation, HDR, edge/NR et tone mapping agressifs si options supportées et amélioration mesurée ; sinon auto. Le flash/torche reste éteint. Mettre preview et analyse sur sorties supportées ; éviter zoom numérique qui n'ajoute pas de résolution. Accéder au plan Y via ImageReader, gérer strides, crop et rotation, associer timestamps CaptureResult/image ; `acquireLatestImage` avec maxImages 3-4 et close en finally. Si surcharge, dropper vieilles images, queue 1-2, jamais accumulation ; la diffusion tolère pertes. Copier uniquement ROI ou utiliser buffer direct JNI avec durée de vie garantie ; ne pas garder Image après close. Limiter capture lorsque UI en arrière-plan ; relâcher caméra à pause, conserver état. Gestion des permissions CAMERA et stockage via SAF, aucun INTERNET. Wake lock raisonnable pendant capture foreground, libération à pause. Aucun réglage caméra ne doit être imposé s'il n'est pas supporté.

### 10.2 Boucle adaptative sans retour
1. Recherche écran basse résolution, puis estimation taille projetée des macro-cellules et sous-cellules, contraste/MTF/pilotes.
2. Profil B seul initial ; activer détails si SNR et CRC suffisants. Estimer sur fenêtre 2-5 s, hystérésis activation/désactivation pour éviter oscillation (ex. activation >80 % CRC pilotes/paquets, désactivation <40 %, seuils à calibrer).
3. Comparer candidats acquisition par octets uniques acceptés/s, pas uniquement FPS. Explorer un paramètre à la fois, conserver meilleur après fenêtre stable. Si écran trop petit dans image, guider à rapprocher/centrer ; si flou, autofocus local. Si température monte, réduire résolution/FPS/jobs avec notification. Ne jamais modifier TX. Une webcam médiocre peut utiliser B uniquement ; tout profil non compatible doit afficher motif d'échec concret.
4. Modes utilisateur Auto / Stable / Turbo / Manuel, tous RX-only. Journal diagnostic JSON local exportable par l'utilisateur, pas télémétrie. Capteurs et capacités exacts affichés, y compris mode de capture réel.

## 11. Performances : budget et ambition

P0 à 60 Hz nominal, 18 tuiles, B 10 Hz, trois détails 20 Hz : 1260 paquets/s affichés, 32 octets de payload chacun = 40320 octets/s avant slots manifeste, redondance, fragments perdus, doublons. B seul : 5760 octets/s avant pertes. Manifest 1/16, source/(source+réparation) environ 0,8 : plafond simple utile P0 toutes voies ~30 ko/s, B ~4,3 ko/s, sans compter chevauchements, padding, preuves. Une réception réelle peut être bien inférieure. Ce profil valide architecture et reprise, pas l'objectif de débit. Ne pas extrapoler P0 à 1 Mo/s sans changer la densité/format et mesurer.

Pour futur profil : D=N_cellules*b*f_utiles*eta/8. Exemples optimistes paramétriques, pas mesurés : 1080p écran occupant 80 % du capteur, 4 pixels/côté de cellule, 2 bits, 30 états utiles/s, eta=.60 => ~466 ko/s ; 4K, 90 %, 4 pixels/côté, 3 bits, 60 états utiles/s, eta=.65 => ~6,8 Mo/s. Ces paramètres interagissent ; une cellule ne peut être distinguée que si écran ET caméra la résolvent. Le format physique, la cadence et le budget optique, pas le SHA, dominent. Optimiser en mesurant MTF/BER/CRC, taux de symboles utiles et tail. P1-Turbo : symboles entiers de 256 octets, puis paquets jusqu’à 1024 octets, densité fine, entrelacement, RS/LDPC ; P2 : rolling shutter local ; P3 : exploitation soft, PAM4/8 ; P4 : code externe. Comparer à binaire dense mono-voie pour vérifier que multirésolution améliore le compromis robustesse/débit.

| Débit utile soutenu | 1 Go (10^9 octets) | 10 Go |
|---|---|---|
| 30 ko/s | 9 h 16 | 92 h 36 |
| 100 ko/s | 2 h 47 | 27 h 47 |
| 500 ko/s | 33 min 20 s | 5 h 33 |
| 1 Mo/s | 16 min 40 s | 2 h 47 |
| 5 Mo/s | 3 min 20 s | 33 min 20 s |
| 10 Mo/s | 1 min 40 s | 16 min 40 s |

Critères de recherche : P0 10-30 ko/s toutes voies, stable ; P1 >=100 ko/s sur 1080p grand public ; P2/P3 0,5-1 Mo/s soutenu ; stretch 5 Mo/s sur matériel favorable. Aucun chiffre n'est garanti. 1 Gio = 2^30 octets, 1 Go = 10^9. Toujours donner unités et conditions. Gros fichiers : validation 1 Gio sur matériel réel, test logique 10/100 Gio, 10 Gio physique si temps raisonnable. La durée du carrousel B seul peut être très longue : pas de magie informationnelle ni compression universelle.

## 12. Simulation, tests et critères d'acceptation

Oracle Python indépendant : paquet, CRC, RS, manifest, Merkle et Haar (fixtures fournies dans ce dossier). L'agent complète encodeur/décodeur RS de référence, RaptorQ de conformité et simulateur optique. Canal synthétique : LUT gamma, gain/offset spatial, ombre/reflets, PSF gaussian 0..3 pixels, bruit shot/read, JPEG simulé facultatif, homographie ±15°, moiré, saturation, rolling shutter rangée et exposure integration, frame drops burst, crops, rotation. Appliquer le flou en lumière linéaire puis caméra non linéaire ; ne pas tester uniquement images idéales. Générer seeds reproductibles, enregistrer paramètres. Corpus fichier : vide, 1 octet, 255/256/257, limite chunk ±1, aléatoire incompressible, fichier réel ZIP, 100 Mio, 1/10/100 Gio logique. Tester troncatures, CRC invalide, preuve invalide, ESI max, tags collision simulée, nom ../../foo, u64 overflow, disque plein, permissions, crash.

| Test | Critère d'acceptation |
|---|---|
| T01 wire | Rust et Python produisent les mêmes vecteurs octet pour octet ; parser fuzz sans panic/alloc non bornée |
| T02 RS | 18 octets erronés corrigés ; 36 effacements corrigés ; au-delà jamais accepter CRC invalide |
| T03 Haar | toutes 16 combinaisons B,H,V,D inversées en domaine linéaire ; moyenne exacte |
| T04 projection | motifs P0 localisés, orientation et 4 voies décodées dans image synthétique sans bruit |
| T05 dégradé | B seul reconstruit fichier complet sur corpus simulé ; B+H/V/D apporte paquets distincts, pas obligation de détails |
| T06 sans ACK | aucun socket/permission INTERNET ; session avec émetteur déconnecté de tous réseaux |
| T07 reprise | couper RX à 15/60/95 %, kill processus, relancer ; chunks vérifiés conservés, final SHA identique |
| T08 asynchrone | 20 offsets de départ, 10-30 % pertes et pertes en rafales ; rapport taux de réussite et p95 temps de fin |
| T09 taille | 1 Gio logique et 10 Gio logique sans lecture fichier intégrale en RAM ; 100 Gio stress facultatif |
| T10 matériel | au moins 3 téléphones (ancien/milieu/haut), 2 écrans (60 et 120 Hz), résolution/cadence réelles consignées |
| T11 endurance | >=30 min réception, température, consommation et stabilité ; 1 Gio physique vérifié avant claim Go |
| T12 UI | débit brut/utile distincts, chunks réels, ETA indéterminée si nécessaire, caméra relâchée à pause |
| T13 aveugle | deux RX avec capacités différentes reçoivent simultanément même fichier depuis même flux ; aucun retour |
| T14 adversarial | bloc corrompu, faux manifeste, taille excessive, conflits, crash commit : pas de fichier final incorrect |

Benchmark : même téléphone, distance, écran, éclairage, payload et temps pour VORQALUX P0/B, P0 toutes voies, QR animé et libcimbar ; au moins 5 répétitions randomisées, publier médiane/p10/p95, temps de préparation, temps de fin et joules/Go si mesurables. Mesurer tail 95->100 %, utile cumulé et efficacité (octets vérifiés / octets physiques émis), taux de pertes par voie. Banc avec trépied puis tenue en main, angles, occultation, éclairages, 0,3-1 m selon écran, écran mat/brillant, PWM/VRR, modèles et versions OS. Enregistrer traces opt-in locales sans données sensibles. Ne pas supprimer les échecs du rapport. Baseline P0 peut être plus lente que cimbar, c'est acceptable comme étape, pas comme résultat disruptif.

## 13. Antériorités, différenciation et propriété intellectuelle

Recherche publique préliminaire 1 décembre 2026. Le transfert écran-caméra, codes animés, rateless, calibration, récupération rolling shutter, adaptation sans retour et chunking sont antériorisés. Ne pas revendiquer leur invention. libcimbar et cimbar-bigfile sont concurrents directs : codes matriciels et codes fontaine, puis découpage de gros fichiers. SoftLight combine informations de confiance et codage rateless ; FareQR traite les images mixtes ; InFrame++ et communications spectrales explorent déjà hiérarchie et multiplexage. Le dossier ne déclare aucune liberté d'exploitation ni brevetabilité.

Hypothèses différenciantes à tester : (A) couches spatiales à moyenne préservée ET horloges imbriquées, chacune autonome sur objet entier ; (B) même identité de symboles entre toutes les voies, sans négociation et avec reprise persistante des fragments ; (C) réparation inter-blocs bornée pour réduire tail sans retour ; (D) récupération régionale + probabilités, combinées à (A)-(C). Critère de nouveauté technique : démontrer une interaction non triviale et un avantage chiffré, pas simplement juxtaposer des briques. Conserver journal daté des expériences, variantes, résultats négatifs et auteurs. Avant publication commerciale/dépôt : recherche Espacenet, PATENTSCOPE, Google Patents, familles EP/US/WO, revendications indépendantes, statut et juridictions ; construire claim chart avec texte exact, élément produit, alternative technique, risque. Un brevet ancien peut être expiré ou avoir une famille active ; ne pas déduire le statut du seul titre. Ne pas copier le code concurrent ; relever licences (y compris transitive) et obligations. Examiner la licence du cœur choisi et standard RaptorQ ; aucun avis juridique dans ce dossier.

Nom : VORQALUX (prononcé vor-ka-lux), tagline « Data travels as light. » ; recherche web exacte n'a pas fait ressortir de résultat identifiable lors du contrôle préliminaire, mais moteurs non exhaustifs. Vérifier marques proches et classes 9,38,42, registres INPI/EUIPO/WIPO, domaines, app stores et identifiants GitHub avant dépôt. Le projet peut changer de marque sans altérer les magic bytes de protocole. Pas de logo commandé à ce stade.

### Sources et liens de départ (consultation 01/12/2026)
- Du, Liando, Li, SoftLight, IEEE INFOCOM 2016, puis TMC 2017 : https://researchportal.hkust.edu.hk/en/publications/softlight-adaptive-visible-light-communication-over-screen-camera/ ; https://researchportal.hkust.edu.hk/en/publications/soft-hint-enabled-adaptive-visible-light-communication-over-scree/
- FareQR, 2020 : https://hhannuaa.github.io/papers/sec_fareqr_2020.pdf (article repéré, analyse détaillée à poursuivre).
- Streaming QR Codes – A Survey, IEEE 2024 : https://ieeexplore.ieee.org/document/10681075
- Display Field Communication, Photonics 2024 : https://doi.org/10.3390/photonics11111000
- CALC, calibration ambient light, 2021 : https://doi.org/10.1016/j.rio.2021.100122
- Spectral Domain-Based Data-Embedding, 2021 : https://www.mdpi.com/2079-9292/10/4/468
- Perspective and capacity : https://www.sciencedirect.com/science/article/pii/S1574119214001849
- libcimbar : https://github.com/sz3/libcimbar ; https://github.com/sz3/libcimbar/blob/master/PERFORMANCE.md ; Android https://github.com/sz3/cfc ; gros fichiers https://github.com/peipei-labs/cimbar-bigfile
- RFC 6330 RaptorQ : https://www.rfc-editor.org/rfc/rfc6330.html ; RFC 6726 FLUTE : https://www.rfc-editor.org/info/rfc6726/ ; BEP52 Merkle : https://www.bittorrent.org/beps/bep_0052.html
- Camera2 : https://developer.android.com/reference/android/hardware/camera2/CameraCharacteristics ; https://developer.android.com/reference/android/hardware/camera2/CaptureRequest ; https://developer.android.com/reference/android/hardware/camera2/CameraDevice ; https://developer.android.com/reference/android/media/ImageReader
- Brevets à analyser : https://patents.google.com/patent/US6798445B1 ; https://patents.google.com/patent/US20050254714A1/en ; https://patents.google.com/patent/US20200145109A1/en ; https://patents.google.com/patent/WO2015053917A1/en
- Recherche marques : https://data.inpi.fr/ ; https://www.tmdn.org/tmview/ ; https://branddb.wipo.int/

## 14. Plan de livraison pour l'agent de code

Jalon M0 : dépôt compilable, docs, CI, ADRs, pin des dépendances, oracle + fixtures. Vérifier P0 contre fixtures ; aucun écran ni caméra nécessaire. M1 : transport logique streaming, manifest, Merkle, RaptorQ, scheduler et journal ; bench 1/10 Gio logique, tests de crash. M2 : simulateur et TX/RX images PNG, RS, Haar, homographie ; capture B puis détails et corpus bruit. M3 : UI PC drop et plein écran, app Android Camera2/Compose avec vrai JNI ; test physique 1 Mio puis 100 Mio ; reprise en live. M4 : endurance 1 Gio, comparatif QR/cimbar, ajuster profils P0-S/P1 ; identifier goulets par trace. M5 : P1/P2/P3 débit, multi-fréquence/rolling shutter, soft ; 0,5-1 Mo/s cible sur matériel favorable. M6 : P4 code inter-blocs, multi-écrans, export vidéo et extension plateformes ; garder compatibilité V1 contenu. Chaque jalon livre code réel, tests, README build/run, logs, limitations et mesures. Aucun faux test ni capture simulée présentée comme hardware. Si matériel absent, fournir APK/installateur si build possible, scripts et protocole de test manuel, marquer NOT RUN les tests physiques.

### Contrats API internes à figer
`prepare(path)->Manifest, ChunkReader`; `read_record(index)->bytes`; `encode_symbol(record,esi)->[u8;256]`; `schedule_next(lane)->Packet`; `encode_packet(packet)->[u8;96]`; `render(4*18 packets)->Frame`; `decode_capture(luma,stride,metadata)->Vec<PacketObservation>`; `ingest(packet)->IngestOutcome`; `try_reconstruct(block)->VerifiedChunk|NeedMore|Quarantine`; `snapshot()->Progress`; `pause()/resume()`. Version et validation des structures C/JNI, pas de panique à travers FFI. Un seul thread possède état DB, jobs FEC sans partage mutable non borné ; erreurs typées, callbacks UI via flux Kotlin. Éviter copies et allocations par cellule. CI Rust fmt/clippy/tests, Android unit/instrumented, Python fixtures diff, fuzz wire, bench reproductible. Publier SBOM et licences. Build release Windows x64 et APK arm64 debug signé localement ; ne pas inventer signature de production. README hors ligne, instructions de sideload explicites. Le système doit pouvoir fonctionner sur un corpus d'images sans matériel pour automatiser la régression.

### Décisions et limites ouvertes
Windows initial, API Android min 26, Rust/wgpu/Compose, P0 6x3, 256 Kio chunks, 256 octets symboles, SHA-256, RaptorQ, RS, noir/gris uniquement sont décisions d'ingénierie proposées, pas exigences imposées par l'utilisateur. Les amplitudes Haar, taille tuile, cadence et scheduler sont à tester. Les fixtures prouvent seulement le sous-ensemble algorithmique exécuté ; pas de PC/Android compilé, pas de preuve de débit, pas de validation physique ni juridique dans ce dossier. Aucune garantie de compatibilité tous matériels ou de transfert rapide de plusieurs Go avec une webcam faible. L'agent doit documenter toute modification normative, générer nouvelles fixtures et incrémenter version si incompatibilité.
