# ADR 0018 : Interface C 3.0 expérimentale (vorqalux.h), table unique des codes, consentement explicite

Date : 2026-12-16 ; Statut : accepté par délégation du propriétaire (pilotage délégué le
2026-12-16), à relire par le pilote ; révisable.

Validation du 2026-12-16 : décisions VALIDÉES par le pilote (ABI 3.0 expérimentale, table unique
des codes, consentement explicite, pas de mode « premier fichier venu »).

Précision du 2026-12-20 (décision 10, liaison JNI de réception dans le contrat de l'ABI 3.x) :
section « Précision du 2026-12-20 » en fin de document.

Précision du 2026-12-21 (ABI 3.1, des ajouts seulement) : section « Précision du 2026-12-21 » en
fin de document.

Précision du 2026-12-23 (ABI 3.2, des valeurs changées sans changement de signature ; fusionnée
dans `main` le 2026-12-23, `bf44e13`) : section « Précision du 2026-12-23 » en fin de document.

Précision du 2026-12-28 (ABI 3.3, une fonction JNI de plus dans `RxNative`) : section
« Précision du 2026-12-28 » en fin de document.

Seconde précision du 2026-12-28 (ABI 3.4 : plusieurs caméras, état de l'appareil, trace ; des ajouts
seulement) : avant-dernière section du document.

Précision du 2026-12-30 (ABI 3.5 : reprise automatique d'un contenu déjà accepté, au choix de l'hôte ;
défaut du SDK Kotlin) : dernière section du document. Elle complète la décision 4.

## Contexte

L'étape MIG-10 du plan de migration (`docs/product/SDK_ARCHITECTURE.md` § 17) doit donner une
interface C aux deux sens et une liaison JNI à paquet neutre. L'analyse du 2026-12-13
(`work/wf/analyse_MIG10.txt`, hors dépôt) laissait des décisions ouvertes : table numérique des
codes (D3), caractère normatif de l'ABI C, modèle C de l'émission (D4), budgets (D5),
consentement (D6), profils (D7), bibliothèques et double export (D8). Le propriétaire a validé
les noms publics le 2026-12-13 (bibliothèques `libvorqalux_rx.so` et `libvorqalux_tx.so`,
en-tête `vorqalux.h`, préfixes `vqrx_` et `vqtx_`, paquet Kotlin `com.vorqalux.sdk`) et, le
2026-12-16, a délégué le pilotage avec la consigne de prendre l'option recommandée par l'analyse
ou, à défaut, la plus prudente. Le présent ADR consigne ces choix.

## Décisions

1. **ABI 3.0 EXPÉRIMENTALE.** `VQ_ABI_MAJOR 3`, `VQ_ABI_MINOR 0` (un seul espace de numéros avec
   le JNI : 1 et 2 = JNI historique), et `VQ_ABI_EXPERIMENTAL 1`. Tant que ce marqueur vaut 1,
   la règle 0.x s'applique : une version mineure peut encore changer une signature ; l'ABI n'est
   pas normative. `vqrx_engine_info_json` et `vqtx_engine_info_json` le disent
   (`"experimental": true`). La figer (marqueur à 0, règles de compatibilité de
   `PUBLIC_API_DESIGN.md` § 16) est une décision du propriétaire, après usage par au moins un SDK.
2. **Deux bibliothèques, aucun symbole commun.** `vorqalux_rx` (crate `vorqalux-capi-rx`,
   `crates/capi/rx`) n'exporte que `vqrx_*`, `vorqalux_tx` (`vorqalux-capi-tx`, `crates/capi/tx`)
   que `vqtx_*` ; chacune a sa version, sa vérification d'ABI et sa dernière erreur par fil. Un
   seul en-tête `crates/capi/include/vorqalux.h` déclare les deux. Pas de bibliothèque combinée
   en 3.0 (la règle « une seule bibliothèque statique Rust par binaire » reste à respecter par
   un intégrateur Apple ; aucune bibliothèque statique n'est produite à ce jour). Les crates de
   bibliothèque portent le nom de fichier validé (`[lib] name`), qui est aussi le nom de crate
   des façades : la façade y est une dépendance renommée (`facade`), la bibliothèque n'est
   produite qu'en `cdylib` (aucune rlib homonyme) et `doc = false` (la documentation de la façade
   garde `target/doc/vorqalux_rx`). Aides communes sans symbole exporté : crate `vq-capi`
   (`crates/capi/common`, couche 4, lue statiquement par les deux).
3. **Table numérique unique des codes** (`vq_abi::status`, macros `VQ_*` de l'en-tête) : valeurs
   de `PUBLIC_API_DESIGN.md` § 7.2 gardées telles quelles (-1 à -27, 0 à 2), complétées par
   `VQ_SKIPPED = 3` (image ignorée sans copie, source en veille ; l'ancien +1 du JNI ne
   pouvait pas garder ce sens, 1 étant `VQ_NO_EVENT`), `VQ_E_CANCELLED = -28` et
   `VQ_E_EMISSION = -29` (codes de l'émission sans valeur jusqu'ici). Correspondances des codes
   textuels des runtimes : `UNKNOWN_MANIFEST` devient `VQ_E_UNKNOWN_SESSION`, `RX` et `JNI`
   deviennent `VQ_E_INTERNAL`. Réservés, non rendus en 3.0 : `VQ_IN_PROGRESS`, `VQ_E_BUSY`,
   `VQ_E_BACKLOG_FULL` (réception P0), `VQ_E_EXPERIMENTAL_DISABLED`, `VQ_E_UNSUPPORTED_FAMILY`
   (familles, MIG-2 bis), `VQ_E_HALTED`. Les codes de l'ABI JNI 2 (`crates/ffi`, `crates/ffi-tx`)
   ne changent pas ; les conflits relevés par l'analyse (C4 : -3, -4, -9, -10, +1 côté JNI) ne
   valent que pour l'ABI 2. Un code n'est jamais renuméroté.
4. **Consentement explicite obligatoire avant toute écriture du fichier offert** (D6, option la
   plus prudente). `vqrx_config.consent` vaut `VQRX_CONSENT_MANUAL` par défaut : rien du fichier
   n'est écrit tant que l'hôte n'a pas appelé `vqrx_confirm` pour la session vue par
   `vqrx_pending_offer` (le récepteur de `vq-rx` garde l'offre en mémoire et ne crée la session
   sur disque qu'à la confirmation). Seule autre valeur : `VQRX_CONSENT_EXPECTED_SHA256`, accord
   donné d'avance pour le SEUL fichier de ce SHA-256 (refus si le SHA-256 est nul). La
   configuration avancée (`advanced_json`) ne peut pas contourner ce choix : les clés `accept`,
   `expect_sha256`, `tag`, `disk_budget_bytes` et `max_file_size_bytes` y sont refusées
   (`VQ_E_INVALID_CONFIG`). Le mode « premier fichier venu » (`accept: first` sans SHA-256) de la
   liaison JNI n'est pas offert en C. Une session déjà acceptée puis interrompue ne reprend PAS
   d'elle-même (correction du 2026-12-16 après relecture, C5) : quand son manifeste est revu, elle
   est offerte par `vqrx_pending_offer`, marquée `VQRX_OFFER_RESUMABLE`, et ne reprend qu'après
   `vqrx_confirm` (ou, sous `VQRX_CONSENT_EXPECTED_SHA256`, si son SHA-256 est celui attendu ;
   jamais pour un autre). Réglage `resume: "manual"` de la session rapide, posé par la
   bibliothèque C et réservé (refusé dans `advanced_json`) ; `vq-rx` le porte
   (`Receiver::set_resume_needs_confirmation`, faux par défaut) : la liaison JNI 2 et
   l'application Android gardent leur reprise automatique, inchangée. Le magasin lui-même
   (dossier, index de `vq-rx`) est créé à l'ouverture.
5. **Budgets** (D5) : `disk_budget` OBLIGATOIRE (> 0, sinon `VQ_E_INVALID_CONFIG`), appliqué par
   le récepteur à la confirmation, PAR SESSION : taille du fichier offert + plafond de ses
   temporaires ; ce n'est pas un plafond du magasin (plusieurs sessions persistées s'ajoutent ;
   `vqrx_sessions_json` et `vqrx_delete_session` permettent de les gérer). PAS de budget mémoire en
   3.0 : le runtime n'en applique aucun, et un champ exigé mais sans effet tromperait
   l'intégrateur ; il s'ajoutera par `struct_size` quand le moteur le tiendra.
6. **Profils** (D7) : réception FF1 seule (session rapide `FastSession`) ; P0 reste réservé à la
   liaison JNI historique. Aucune famille de reconstruction n'est exposée (MIG-2 bis non faite).
7. **Modèle C de l'émission** (D4) : celui, éprouvé, du moteur de l'émission tirée par l'hôte
   (`vorqalux_tx::runtime::host`, descendu de `vq-ffi-tx` à MIG-10b, employé par l'application
   Android) et non l'esquisse de `PUBLIC_API_DESIGN.md` § 7.4 : préparation d'un fichier ou
   d'octets, prévisualisation sans poignée, démarrage dans une zone (`vqtx_surface` à
   `struct_size`), `vqtx_stage` dans un tampon de l'appelant (Y8 ou RGBA), `vqtx_commit`,
   `vqtx_on_vsync` (instant dans l'horloge de l'hôte), `vqtx_halt` (arrêt immédiat, tout fil),
   bilan. Ni source à rappel (`read_at`), ni bail, ni reprise (checkpoint) en 3.0.
8. **En-tête écrit à la main**, sans générateur (pas de dépendance nouvelle), vérifié par des
   tests : mêmes fonctions et mêmes types que les points d'entrée Rust, mêmes valeurs des macros,
   mêmes champs dans le même ordre, mêmes décalages (`offsetof`) et mêmes tailles vus par le
   compilateur C, en C et en C++ (MSVC sous Windows) ; un programme qui appelle chaque fonction ;
   symboles réellement exportés (`dumpbin`) égaux à ceux de l'en-tête et du JNI (correction du
   2026-12-16, C1, C2). Sans compilateur C, ces essais échouent, sauf saut autorisé par
   `VQ_CAPI_SANS_COMPILATEUR`, que `tools/ci.sh` écrit au bilan (NOT RUN).
9. **Frontière** : `unsafe` limité aux modules `exports` (points d'entrée C) et `jni_sdk`
   (liaison JNI du SDK) de chaque bibliothèque et à `vq-capi`, chaque bloc commenté (`SAFETY`) ;
   contrôles de nullité, de longueur, de `struct_size` et d'UTF-8 avant toute vue sur la mémoire
   de l'appelant, jamais de `&mut [u8]` sur un tampon de l'appelant (copie par pointeur brut,
   correction du 2026-12-16, R1) ; garde anti-panique à chaque entrée ; après une panique ou
   toute erreur interne (`VQ_E_INTERNAL`), la poignée est fermée (`VQ_E_CLOSED`), seules la
   destruction et, en émission, l'arrêt (`vqtx_halt`) restent permis (correction du 2026-12-16,
   C4). Poignées marquées par sens (octet de poids fort 0x52 pour la réception, 0x54 pour
   l'émission) : une poignée de l'autre sens est refusée (C3). Règle évolutive de `struct_size`
   (C6) : en entrée, toute taille de celle de la 3.0 à celle de la bibliothèque (champs absents à
   zéro), au-delà octets nuls exigés ; en sortie, `min(struct_size, taille connue)` octets écrits
   et rendus dans `struct_size` ; champs `reserved` exigés nuls. Tampons d'entrée empruntés
   pendant l'appel ; sorties textuelles en deux temps (`needed` compte le zéro terminal).

10. **Liaison JNI 3 à paquet neutre** (étape MIG-10e). Les fonctions JNI du SDK Kotlin
    (`com.vorqalux.sdk`) sont dans les MÊMES bibliothèques que l'interface C (`vorqalux_rx`,
    `vorqalux_tx`) et sur la même couche de poignées (`receiver.rs`, `sender.rs`) : classes
    internes `com.vorqalux.sdk.internal.RxNative` et `TxNative`, symboles exportés
    `Java_com_vorqalux_sdk_internal_*`. Pas de `JNI_OnLoad` ni de `RegisterNatives` en 3.0 : le
    paquet neutre découple déjà les symboles de la classe de l'application ; un `JNI_OnLoad` dans
    chaque bibliothèque serait le seul symbole commun aux deux (hypothèse de résolution par
    bibliothèque sous ART non vérifiée) ; les noms exportés restent contrôlables comme ceux de
    l'ABI 2 (essai `jni_functions_match_the_kotlin_declarations` de chaque bibliothèque : noms
    des fonctions = `external fun` du Kotlin). Le natif ne lève aucune exception Java : il rend
    un code de la table unique (ou `null`) et retient le dernier code et le dernier message du fil ;
    le SDK Kotlin en fait des `VorqaluxException(code, message)`. Double export : `libvq_ffi.so`
    et `libvq_ffi_tx.so` (ABI JNI 2, classes `com.vorqalux.receiver.*`) restent inchangés tant
    que l'application n'a pas basculé (MIG-10f, hors de ce lot) ; le SDK est un module Gradle
    séparé (`apps/android/sdk`) dont l'application ne dépend pas encore.

## Conséquences

- Un intégrateur C peut recevoir (FF1) et émettre (FF1) un fichier sur PC sans Rust ; les
  programmes `crates/capi/examples/vqrx_recevoir.c` et `vqtx_emettre.c` en sont la démonstration
  testée (TEST sur Windows, MSVC : réception identique à celle appelée en Rust ; états émis
  identiques à ceux du moteur appelé en Rust et relus par le récepteur Rust et par le programme C
  de réception). Sous Linux, Android et macOS : compilation des bibliothèques à vérifier par
  cible, programmes C NOT RUN.
- Le moteur de l'émission tirée par l'hôte reçoit la nature de l'écran de son hôte
  (`TxEngine::with_nature`, ajout de MIG-10d) : le journal et le bilan d'une émission par l'ABI C
  ne se disent pas « écran Android » ; `TxEngine::new` garde la nature d'Android (liaison JNI 2
  inchangée).
- La liaison JNI 3 (MIG-10e) reprend la même table de codes et les mêmes règles de consentement.
- Le marqueur expérimental impose aux SDK (Kotlin, futurs Swift, C#, Python) de vérifier l'ABI à
  chaque chargement et de ne pas mélanger les versions.

## Alternatives examinées

| Option | Raison du rejet |
|---|---|
| ABI 3.0 normative d'emblée | aucun SDK ne l'a encore employée ; la geler maintenant figerait des choix non éprouvés (consentement, budgets, modèle d'émission) |
| Bibliothèque combinée seule | contraire aux noms validés (un intégrateur peut n'embarquer qu'un sens) ; reste possible plus tard sous un troisième nom |
| Table du § 7.2 sans ajout | l'émission n'aurait eu aucun code pour l'annulation et l'erreur d'émission ; +1 aurait eu deux sens |
| Reprendre les codes de l'ABI JNI 2 | conflits C4 de l'analyse (-3, -4, -9, -10 n'ont pas le même sens entre réception et émission) |
| `accept: first` permis en C | un fichier quelconque serait écrit sans accord, contraire à la consigne de prudence |
| `cbindgen` pour l'en-tête | dépendance nouvelle ; l'en-tête est court et vérifié par tests |

## Précision du 2026-12-20 : la liaison JNI de réception dans le contrat de l'ABI 3.x

Décision du pilote, par délégation du propriétaire, à la demande d'une application qui embarque
VORQALUX : elle compile `RxNative.kt` tel quel et appelle les fonctions `vqrx_` et celles de
`RxNative` sur les mêmes poignées. Les décisions ci-dessus ne sont pas réécrites ; cette section
complète la décision 10.

- Le nom de la classe `com.vorqalux.sdk.internal.RxNative` (donc les noms des symboles
  `Java_com_vorqalux_sdk_internal_RxNative_*` exportés par `vorqalux_rx`), la signature JNI de
  chacune de ses fonctions et le fait que ses poignées sont celles des fonctions `vqrx_` de la même
  bibliothèque (une seule table, `crates/capi/rx/src/receiver.rs`, appelée par `exports.rs` et par
  `jni_sdk.rs`) font partie de l'ABI de `vorqalux_rx`. Ils sont versionnés par la même paire
  majeure.mineure (`VQ_ABI_MAJOR`, `VQ_ABI_MINOR`) et soumis à la MÊME règle que les fonctions
  `vqrx_`, ni plus stricte ni plus lâche.
- Aujourd'hui, tant que `VQ_ABI_EXPERIMENTAL` vaut 1 (décision 1, inchangée), une version mineure
  peut encore changer une signature, de `RxNative` comme des fonctions `vqrx_` ; tout changement
  est annoncé par le numéro d'ABI et par le `CHANGELOG.md`. Quand le marqueur sera levé (décision
  du propriétaire), une version mineure n'apportera plus que des ajouts, pour `RxNative` comme pour
  les fonctions C.
- Pour un intégrateur : malgré le mot `internal` du paquet, il peut compiler `RxNative.kt` tel
  quel, pris à une étiquette donnée, et s'appuyer sur `vqrx_check_abi` (ou `nativeCheckAbi`), qui
  refuse une bibliothèque d'une autre majeure ou d'une mineure plus ancienne que celle demandée.
  `TxNative` n'est pas visée (non demandé).
- Garde-fou existant : l'essai `jni_functions_match_the_kotlin_declarations`
  (`crates/capi/rx/src/entete.rs`, contrôle `jni_signatures` de
  `crates/capi/testsupport/entete_checks.rs`) vérifie que `RxNative.kt` et le code Rust ont les
  mêmes noms et les mêmes types JNI. Il garde leur ACCORD, pas leur STABILITÉ : un changement fait
  des deux côtés à la fois passe. Une liste figée des signatures, comparée par cet essai (un
  changement y deviendrait visible), viendra avec l'ABI 3.1.
- État : poignées communes LUES dans le code ; VORQALUX n'a pas construit `libvorqalux_rx.so` pour
  Android et ne les a pas essayées dans un processus Android (NOT RUN de notre côté). Au
  2026-12-27 : bibliothèque construite pour Android (`tools/build-android-sdk-libs.sh`), toujours
  pas essayée dans un processus Android.

## Précision du 2026-12-21 : ABI 3.1, des ajouts seulement

Lot `IND-I1-35`, à la demande d'une application qui embarque VORQALUX (demandes R9, R5 et R2),
dans le lot annoncé de `vqrx_classify_delivered`. Les décisions et la précision ci-dessus ne sont
pas réécrites ; celle-ci dit ce qui entre en 3.1 et pourquoi ce sont des ajouts.

- `VQ_ABI_MINOR` passe à 1, pour les deux bibliothèques (une seule paire majeure.mineure) ;
  `VQ_ABI_EXPERIMENTAL` reste à 1 (décision 1 inchangée).
- Entrent en 3.1 :
  1. `VQ_PIXEL_YUYV` (6, valeur de `PUBLIC_API_DESIGN.md` § 7.2), admis par `vqrx_submit_frame` :
     luminance et couleur entrelacées (`Y0 U Y1 V`), largeur paire, `row_stride` d'au moins
     `2 * width`, tampon d'au moins `(height - 1) * row_stride + 2 * width` octets. La luminance
     est extraite pendant la copie que la session rapide fait déjà (pas de pixel 2,
     `FastSession::submit_strided`, `Ff1Realtime::submit_strided`), sans plan intermédiaire.
     `FastSession::submit` et `submit_source`, qu'emploient les liaisons JNI, refusent toujours
     tout pas de pixel autre que 1. Largeur impaire, pas de ligne trop court, format inconnu :
     `VQ_E_INVALID_ARGUMENT` ; tampon trop court : `VQ_E_BUFFER_TOO_SMALL`, comme en Y8.
  2. `profile_details` dans le JSON de `vqrx_engine_info_json` et de `vqtx_engine_info_json` :
     un objet par profil de `profiles` (`id`, `revision`, `banner_version`), aujourd'hui
     `[{"id": "FF1", "revision": "H", "banner_version": 241}]`. Les valeurs viennent des
     constantes `PROFILE_ID`, `PROFILE_REVISION` et `VERSION` de `vq-ff1`, réexportées par le
     module `ff1` des deux façades. `profiles` et les autres champs ne changent pas. C'est ce que
     la précision du 2026-12-20 de l'ADR 0014 annonçait pour l'ABI C 3.1.
  3. `vqrx_classify_delivered` (sans poignée) et `VQRX_DELIVERED_HEAD_BYTES` : la fonction pure
     du cœur de réception de l'ADR 0019 (`vorqalux_rx::delivered::classify_delivered`), sans
     seconde implémentation, qui rend le JSON `vorqalux-delivered-1` dans un tampon de
     l'appelant. Elle classe seulement : elle n'ouvre rien, ne lit aucun fichier, ne touche pas
     au réseau et ne dit rien de la sûreté d'un lien.
  4. Liste figée des fonctions JNI de `RxNative` (`crates/capi/rx/jni_rxnative.txt` : symbole et
     signature JNI des 19 fonctions), comparée par l'essai
     `jni_functions_match_the_kotlin_declarations` : le garde-fou annoncé par la précision du
     2026-12-20. Aucune fonction de `RxNative` n'a changé ; `TxNative` n'a pas de liste.
- Pourquoi ce sont des ajouts : aucune fonction, structure, champ, taille ni code de la 3.0 ne
  change, ni aucune valeur de macro hors `VQ_ABI_MINOR`. `vqrx_frame` garde ses champs : `pixel_format` admet une valeur de plus,
  que la 3.0 refusait, et le chemin d'une image Y8 est celui de la 3.0. Une fonction et deux
  macros s'ajoutent ; le JSON d'identité gagne un champ et garde les autres. Vu le 2026-12-21 sous
  Windows avec MSVC : en-tête de la 3.1 sans ses commentaires, comparé à celui de la 3.0, une
  ligne changée (`VQ_ABI_MINOR`) et cinq lignes ajoutées (deux macros et la déclaration de
  `vqrx_classify_delivered`) ; symboles exportés de `vorqalux_rx` :
  ceux de la 3.0 plus `vqrx_classify_delivered`, ceux de `vorqalux_tx` inchangés ; programmes
  C d'exemple de la 3.0, compilés contre l'en-tête de la 3.0 et liés aux bibliothèques de la
  3.1 : émission puis réception d'un fichier, même SHA-256. Effets visibles pour un hôte de la
  3.0, tous voulus : `vqrx_abi_version` et `vqtx_abi_version` rendent `0x00030001`, et
  `abi_minor` vaut 1 dans le JSON d'identité ; `vqrx_check_abi(3, 1)` et `vqtx_check_abi(3, 1)`
  rendent `VQ_OK` au lieu de `VQ_E_ABI_MISMATCH` ; `pixel_format` 6 est admis au lieu d'être
  refusé ; le texte (non contractuel) du message d'un format refusé change (« pixel_format N :
  VQ_PIXEL_Y8 ou VQ_PIXEL_YUYV attendu » au lieu de « … seul VQ_PIXEL_Y8 est admis en 3.0 »), son
  code reste `VQ_E_INVALID_ARGUMENT`. Les codes et les messages du chemin d'une image Y8 sont
  ceux de la 3.0 à l'octet (relecture adverse du 2026-12-21, sonde compilée contre l'en-tête 3.0
  et lancée contre les deux bibliothèques ; messages figés depuis par un essai). Un hôte qui exige
  l'égalité de version avec la 3.0 échoue : programmes d'appel de la 3.0 dans `testsupport/c`, et
  suite XCTest de l'application iPhone jusqu'à sa correction du 2026-12-21 (majeure égale,
  mineure au moins celle demandée ; NOT RUN, pas de Mac) ; `vqrx_check_abi(3, 0)` répond
  `VQ_OK`.
- État : essais de `crates/capi`, de la session rapide et du SDK Kotlin (JVM) passés sous Windows
  avec MSVC ; gcc sous Linux NOT RUN ; rien de publié, aucune application publiée n'a été
  reconstruite.

## Précision du 2026-12-23 : ABI 3.2, des valeurs changées sans changement de signature (fusionnée dans `main` le 2026-12-23, `bf44e13`)

**`VQ_ABI_MINOR` vaut 2**, pour les deux bibliothèques ; mineure plutôt que
majeure : confirmé par le propriétaire le 2026-12-23 (voir plus bas). La règle écrite plus haut dit que
« tout changement est annoncé par le numéro d'ABI et par le `CHANGELOG.md` », dans une phrase qui parle des signatures ; elle est suivie ici pour des valeurs dont le sens change.
`VQ_ABI_EXPERIMENTAL` reste à 1. Ce qu'un hôte écrit pour la 3.1 voit changer, en réception :

1. le sens de `symbols_needed` et `symbols_useful` (détail ci-dessous) ;
2. l'instant de fin d'un petit fichier : il peut être complet avant 1 024 symboles reçus (ADR 0022).
   Un hôte qui relève la progression à intervalles peut ne voir aucun état intermédiaire (DÉDUIT) ;
3. le champ `host` d'un lien reçu (`vqrx_classify_delivered`), rendu en minuscules ASCII. Ce
   changement est entré dans les sources publiques SOUS LE NUMÉRO 3.1, entre deux instantanés (le
   59e rend la casse reçue, le 60e les minuscules, tous deux du 2026-12-22), sans changement de
   numéro : « 3.1 » ne dit donc pas laquelle des deux formes on a. La 3.2 est le premier numéro qui
   garantit les minuscules (`IND-I2-20`, ADR 0019, précision 14).

Rien ne change à l'émission. `vqrx_check_abi` et `vqtx_check_abi` acceptent 3.0, 3.1 et 3.2, et
refusent 3.3 : un hôte de la 3.0 ou de la 3.1 n'est pas refusé, il reçoit les nouvelles valeurs. Celui
qui en dépend demande la 3.2. Rien de la 3.1 ni de la 3.2 n'est publié en binaire ni sous une
étiquette ; ce qui est publié porte la 3.0. (Note du 2026-12-25 : ce n'est plus vrai. L'en-tête 3.2 est
dans le dépôt public depuis l'étiquette `windows-v0.3.2` du 2026-12-23, et l'application iPhone 0.3.3, en
ligne sur l'App Store depuis le 2026-12-24, contient la 3.2. Aucune bibliothèque n'est publiée seule.)
L'interface JNI historique (`crates/ffi`) passe de 2.6 à
2.7 pour les mêmes changements, comme la 2.4 pour un défaut modifié.

### Mineure plutôt que majeure : confirmé par le propriétaire le 2026-12-23

`PUBLIC_API_DESIGN.md` § 16 range un changement de sens d'un champ parmi les changements incompatibles,
donc de majeure, pour l'ABI C comme pour le JNI. Constat de la relecture adverse du 2026-12-23 :

- **ABI C : pas de contradiction** si l'on suit cet ADR, qui diffère le § 16 tant que
  `VQ_ABI_EXPERIMENTAL` vaut 1 (décision 1 : une mineure peut même changer une signature ; lever le
  marqueur met le § 16 en vigueur). Le § 16 ne rappelle pas cette exception : lu seul, il dit le
  contraire.
- **Interface JNI de l'application, 2.7 : écart réel au § 16.** Elle n'a pas de marqueur expérimental.
  La mineure est prise sur le précédent de la 2.4 (un défaut modifié) ; son seul hôte connu est
  l'application Android du même dépôt.

| Choix | Coût pour un hôte existant |
|---|---|
| Mineure (3.2 et 2.7, choix retenu) | rien à changer pour se lier ; les nouvelles valeurs arrivent sans refus. Un hôte qui recalcule C·K, ou qui prend l'égalité pour la fin, se trompe en silence, sauf s'il lit le journal |
| Majeure pour l'ABI C (4.0) | tout hôte qui demande la majeure 3 est refusé : application iPhone, SDK Kotlin et intégrateurs doivent changer leur demande, même s'ils ne lisent pas ces champs. Personne ne reçoit les nouvelles valeurs sans le savoir |
| Majeure pour le JNI | le numéro suivant, 3, est déjà celui de l'ABI commune. L'application exige l'égalité de la majeure : elle devrait changer en même temps |

**Confirmé par le propriétaire le 2026-12-23** : mineure, 3.2 pour l'ABI C et 2.7 pour l'interface JNI de
l'application. L'écart au § 16 décrit ci-dessus demeure.

### Les deux champs de progression

Lot 2 de l'ADR 0022 (accepté le 2026-12-23, `IND-I1-37`). Aucune signature, structure, taille, macro hors
`VQ_ABI_MINOR` ni aucun champ ne change, et `crates/capi/rx/jni_rxnative.txt` garde les mêmes fonctions.
Deux champs existants de `vqrx_progress_info`, donc de `nativeProgress` de `RxNative`, changent de VALEUR :

- `symbols_needed` : K symboles par morceau, moins le bourrage que le récepteur connaît pour le dernier
  morceau (avant : C·K). Un texte de 55 octets : 1 au lieu de 1 024 ; 300 Kio : 1 202 au lieu de
  2 050 ; fichier vide : 1, car 0 reste « sans session ». Fixe pendant une session.
- `symbols_useful` : le même bourrage n'est pas compté ; jamais plus que `symbols_needed`.

Ce qu'un hôte voit changer : pour un petit fichier, le rapport des deux avance avec les symboles qui
comptent, au lieu de rester près de 0 puis de sauter. **L'égalité ne veut pas dire « fichier reçu »** :
c'était déjà vrai (un morceau peut demander un symbole de plus que K), c'est maintenant durable si le
bourrage connu ne suffit pas (bourrage non nul reçu, plafond d'essais atteint, symboles faux). Les deux
valeurs restent alors égales pendant que la réception continue, sans fin si l'émission est incohérente.
Un hôte doit attendre l'état `VQRX_STATE_COMPLETE` (SHA-256 du fichier entier égal au manifeste, fichier
publié), et surveiller le signal jusque-là. Tous les morceaux vérifiés ne suffisent pas : l'état
`FINAL_VERIFY` précède cette comparaison. `VQRX_PROGRESS_FINISHED` dit seulement que `vqrx_finalize` a été
appelée, même si rien n'a été reçu. Un hôte qui recalcule C·K ne retrouve plus le total.

Essais : `version_and_abi_check`, `version_and_identity`,
`small_file_progress_counts_only_what_the_file_needs` et
`complete_means_received_and_finished_means_finalized`, sous Windows avec MSVC ; suite Linux (gcc 15.2)
passée sur `681052d` (relevé du pilote). NOT RUN :
XCTest de l'iPhone (pas de Mac ; la suite demande une mineure « au moins » : seul un commentaire y change).

## Précision du 2026-12-28 : ABI 3.3, une fonction JNI ajoutée à `RxNative`

**`VQ_ABI_MINOR` vaut 3**, pour les deux bibliothèques (une seule paire majeure.mineure) ;
`VQ_ABI_EXPERIMENTAL` reste à 1. Le SDK Kotlin dit si un contenu reçu est un fichier, un texte ou un lien
(ADR 0019) ; il lui fallait la règle que l'interface C rend depuis la 3.1.

- Un ajout seulement : `RxNative` passe de 19 à 20 fonctions. `nativeClassifyDelivered(String, byte[])` rend
  la réponse JSON de `vqrx_classify_delivered`, par la même fonction du cœur
  (`receiver::classify_delivered_json`). Liste figée complétée d'une ligne ; aucune autre signature ne change.
- Aucune fonction `vqrx_` ni `vqtx_`, aucune structure, aucune valeur ni macro ne change hors
  `VQ_ABI_MINOR`. Rien ne change à l'émission.
- Conforme à la règle du 2026-12-20 : l'ajout est annoncé par le numéro d'ABI et par le `CHANGELOG.md`. Un
  intégrateur qui compile `RxNative.kt` demande `nativeCheckAbi(3, 3)` s'il emploie cette fonction.
- `vqrx_check_abi` et `vqtx_check_abi` acceptent 3.0 à 3.3. Un hôte de la 3.2, dont l'application iPhone,
  n'a rien à changer. Le SDK Kotlin demande la 3.3 au lieu de la 3.0 : une bibliothèque plus ancienne est
  refusée au premier emploi (`E_ABI_MISMATCH`).
- État : TEST sous Windows avec MSVC et sur la JVM d'un PC ; bibliothèques Android construites et contrôlées
  (`tools/build-android-sdk-libs.sh` : 20 symboles JNI), jamais chargées. NOT RUN : Linux, macOS, XCTest de l'iPhone,
  tout appareil Android. Rien de publié sous ce numéro. (Note ajoutée le même jour : ce n'est plus vrai. Les
  deux bibliothèques en 3.3 sont publiées en archives, release `capi-v3.3.0`, pour Windows x64, Linux x86_64 et
  Mac Intel, chacune construite et contrôlée sur son système avec une réception simulée.)

## Seconde précision du 2026-12-28 : ABI 3.4, plusieurs caméras, état de l'appareil et trace

Décision du propriétaire du 2026-12-28 : ces trois capacités de l'ancien pont Android (`crates/ffi`)
entrent dans l'interface C, puis dans le SDK Kotlin, pour que l'application puisse quitter ce pont en
réception FF1. **`VQ_ABI_MINOR` vaut 4** pour les deux bibliothèques ; `VQ_ABI_EXPERIMENTAL` reste à 1. Des
ajouts seulement : six fonctions `vqrx_`, deux structures, leurs macros, six fonctions JNI de `RxNative` (26
en tout). Rien ne change à l'émission. Les décisions 4 (reprise) et 6 (P0) ne changent pas.

Section réécrite le jour même après relecture adverse, avant toute publication : géométrie retirée, veille
et erreurs de la trace précisées, trace bornée.

**Règle : n'entre que ce qui sert.** Un champ entre s'il agit sur la réception, ou si la décision du propriétaire
le nomme (pose, sensibilité ISO, état de l'appareil : recopiés dans l'instantané et la trace, rien de plus), et si
l'application le remplit. Les structures annoncent leur taille : un champ s'ajoutera quand un usage existera.

| Capacité | Ce que fait l'ancien pont | Ce qui entre en 3.4 |
|---|---|---|
| Plusieurs caméras | `nativeFastDeclareSource` (JSON), `nativeFastSubmitFrameSource`, `nativeFastStopSource` : un pipeline par source, une seule réception | `vqrx_declare_source` et `vqrx_source_config`, `vqrx_submit_source_frame` et `vqrx_observation`, `vqrx_stop_source`, `VQRX_MAX_SOURCES` (8) |
| État de l'appareil | `nativeFastSetDeviceState` (JSON) : température, batterie. Le moteur n'en fait RIEN d'autre que de les recopier dans l'instantané et la trace | `vqrx_set_device_state`, même JSON |
| Trace | `nativeFastStartTrace(chemin)`, `nativeFastStopTrace` : l'instantané, une ligne JSON par seconde, dans un fichier local, sans borne | `vqrx_start_trace` (chemin et borne), `vqrx_stop_trace` (dit comment elle a fini) |

**Plusieurs caméras.**

- La source 0 existe dès `vqrx_open` et reste celle de `vqrx_submit_frame`. `vqrx_submit_source_frame(h, 0,
  image, NULL)` fait la même chose. Une réception à une caméra ne change pas.
- `vqrx_source_config` : fils d'analyse, fils du code correcteur, veille. Tout à zéro vaut les défauts. Une
  source en marche ne change pas de fils (`VQ_E_INVALID_STATE`) : l'arrêter d'abord. Le plafond de fils est
  `max_pipeline_threads`, dans `advanced_json`.
- **Veille.** Dès que deux sources sont en marche, le moteur met en veille une source non exemptée après 60
  images traitées sans bandeau : une image sur 10 est analysée, les autres rendent `VQ_SKIPPED`. Dans le
  moteur, la première source déclarée n'est exempte que tant qu'aucune ne l'est explicitement : exempter la
  source 1 retirait donc son exemption à la source 0, y compris pour `vqrx_submit_frame`. La couche C garde
  l'exemption de la source 0 tant que l'hôte ne la déclare pas avec `VQRX_STANDBY_ALLOWED`. L'ancien pont ne
  change pas.
- `vqrx_observation`, facultative : génération de la capture, pose, sensibilité ISO. Un changement de génération
  fait repartir la numérotation des images sans perte déduite d'un saut ; `dropped_before` reste compté. Bit de présence inconnu, `reserved` non nul, pose
  négative : refus. `vqrx_frame` continue d'ignorer ses bits inconnus, comme depuis la 3.0.
- Les deux formats d'image sont admis pour toute source. Le moteur savait le faire ; seule manquait une
  fonction publique du runtime (`FastSession::submit_source_strided`).
- Source jamais déclarée, arrêtée ou hors de 0 à 7 : `VQ_E_INVALID_STATE` à la soumission, code déjà prévu
  pour ce cas (`submit_code`). À la déclaration et à l'arrêt, un indice hors bornes est un argument faux :
  `VQ_E_INVALID_ARGUMENT`.
- Le détail par source se lit dans `vqrx_snapshot_json` (`sources`, `fusion`), inchangé.

**État de l'appareil.** Aucune valeur n'agit sur la réception, et la bibliothèque ne lit aucun capteur : c'est
une annotation pour qui relit un instantané ou une trace. D'où un JSON, et pas une structure qui figerait des
champs propres à Android. Champ inconnu, ou JSON qui n'est pas un objet : refus.

**Trace.** Rien n'est écrit sans cet appel. Le fichier est créé ou REMPLACÉ à l'endroit que l'hôte donne, un lien
symbolique est suivi ; il ne contient aucun octet du fichier reçu, mais son nom, sa taille, son SHA-256 et le
chemin du fichier publié : à traiter comme une donnée de l'utilisateur. Contenu non contractuel, comme
l'instantané. Une ligne fait de 11 à 23 Kio pour une ou deux sources, de 40 à 46 Kio pour huit : le fichier est donc
borné, à 128 Mio si l'hôte ne dit rien, et la trace s'arrête d'elle-même avant de dépasser. Une erreur
d'écriture ferme la trace, jamais la réception. `vqrx_stop_trace` dit la fin une fois : `VQRX_TRACE_CLOSED`,
`VQRX_TRACE_LIMIT_REACHED`, `VQRX_TRACE_NONE`, ou `VQ_E_IO` ; un nouveau démarrage l'oublie.

**Effets sur l'ancien pont.** Le moteur est commun aux deux ponts. Aucun chemin normal de l'application ne
change ; ce qui change ne se voit que sur une erreur ou un cas limite :

- même chemin repris, ou deux démarrages simultanés : l'ancienne trace est fermée avant que la nouvelle crée
  son fichier, sous un seul verrou ; le fichier n'est plus abîmé ;
- nouvelle trace impossible à créer : l'ancienne est déjà fermée ;
- première ligne non écrite : l'appel rend toujours l'erreur, mais la trace est fermée au lieu de rester en
  cours ;
- ligne d'arrêt de l'ancienne trace en échec : la nouvelle démarre, au lieu de rendre cette erreur ;
- `resume` ne rend plus l'erreur d'une trace ;
- ligne `finish` en échec : trace fermée et erreur dite dans `background_error`, au lieu d'être ignorée ;
- trace saine démarrée après une trace en erreur : `background_error` n'en garde plus la mention ;
- session fermée : le fichier de trace n'est plus créé ni vidé ;
- compteur de pertes et cadence saturés au lieu de déborder ;
- première génération donnée après des images sans génération : la numérotation repart, comme entre deux
  générations (`note_generation`). L'application la donne à toutes les images d'une source, ou à aucune ;
- fil refusé par le système : erreur `IO` (`IOException`) au lieu de `INVALID_ARGUMENT`, comme pour le fil
  d'ingestion, et une source arrêtée garde ses réglages. Dans l'interface C, `vqrx_resume` rend alors
  `VQ_E_IO`, et `vqrx_open` aussi, au lieu de `VQ_E_INVALID_CONFIG`.

L'ancien pont garde le reste : pas de borne, et un arrêt qui ne dit rien d'une erreur passée.

**Ce qui n'entre pas.** Du JSON de déclaration de l'ancien pont : la description de la caméra (`info` : nom,
dimensions, format, orientation, focale, zone, géométrie intrinsèque et extrinsèque, distorsion, base de temps,
synchronisation), que le moteur recopie sans l'employer, et la file d'entrée par source, que l'application ne
règle pas. Par image : le décalage de lecture, recopié sans emploi, la mise au point et l'indice de qualité. Le
relevé d'images (`nativeStartFrameDump`) et `nativeSetThermalStatus` appartiennent à la réception P0.

**Kotlin.** `VorqaluxReceiver` gagne `declareSource`, `submitSourceFrame`, `stopSource`, `setDeviceState`,
`startTrace`, `stopTrace`. `submitSourceFrame` porte aussi `droppedBefore`, que `submitFrame` n'a pas et que
l'application transmet à chaque image. `SubmitOutcome` gagne `UNKNOWN_SOURCE` : une image encore en vol
quand sa source est arrêtée ne doit pas lever d'exception sur le fil de la caméra. C'est une rupture à la compilation pour un
`when` qui énumérait toutes les valeurs, admise parce que le SDK n'est pas publié ; garder une branche `else`.

**Compatibilité.** Un programme compilé pour la 3.3 n'a rien à changer : `vqrx_check_abi(3, 3)` reste acceptée.
Le SDK Kotlin demande la 3.4.

**État.** TEST sous Windows avec MSVC et sur la JVM d'un PC, images simulées : deux sources rendent le même
fichier, de même SHA-256, qu'une seule ; les programmes C compilés avec l'en-tête 3.3 passent avec la
bibliothèque 3.4. NOT RUN : Linux, macOS, iOS, tout appareil Android, de vraies caméras. Rien de publié sous ce
numéro. (Note du 2026-12-29 : ce n'est plus vrai. Les deux bibliothèques en 3.4 sont publiées en archives,
release `capi-v3.4.0`, pour Windows x64, Linux x86_64 et Mac Intel, chacune contrôlée sur son système ; suite
complète passée sous Linux, essais de l'interface passés sur un Mac Intel. Restent NOT RUN : Apple Silicon, iOS,
tout appareil Android, de vraies caméras.)

## Précision du 2026-12-30 : ABI 3.5, reprise automatique d'un contenu déjà accepté

Décision du propriétaire du 2026-12-30 (D7), à la question « Reprise d'une session interrompue dans le SDK :
automatique ou sur nouvel accord. La bascule de l'application Android sur le SDK en dépend. » : « auto ».
La décision 4 exigeait un nouvel accord partout. Un seul ajout : la valeur
`VQRX_CONSENT_MANUAL_AUTO_RESUME` (2) de `vqrx_config.consent`. **`VQ_ABI_MINOR` vaut 5** pour les deux
bibliothèques ; `VQ_ABI_EXPERIMENTAL` reste à 1.

| Appelant | Défaut avant | Défaut maintenant |
|---|---|---|
| C, `vqrx_open` | nouvel accord (`VQRX_CONSENT_MANUAL`, 0) | **inchangé** ; reprise automatique en demandant la valeur 2 |
| JNI, `nativeOpen` de `RxNative` | valeur passée par l'appelant | inchangé, signature comprise ; admet 2 |
| **SDK Kotlin, `VorqaluxReceiver.open`** | nouvel accord | **CHANGÉ : reprise sans question** ; `Config.askBeforeResume` redemande |

**Pourquoi le défaut change en Kotlin et pas en C.** L'AAR n'est publié nulle part : personne ne dépend de
son ancien défaut. L'interface C l'est (3.3 et 3.4) : lui retirer une question par un simple remplacement de
la bibliothèque ôterait un accord à des hôtes qui comptent dessus, sans qu'ils recompilent rien. Étendre la
décision au défaut du C reste possible ; c'est une question ouverte pour le propriétaire.

**Règle.** Le moteur est celui de l'application Android, le parcours non : l'application décide aussi dans son
interface (`ConsentGate` garde ses refus, une offre vue pendant une réception n'est pas montrée) et finalise dès
la fin du premier fichier. Reprendre seulement son réglage du moteur (`resume: "auto"`) laissait un contenu
refusé reprendre après un autre (relecture du 2026-12-30). D'où une règle à part dans le moteur,
`ResumeRule::AutoUnlessOffered` ; `Auto`, celle de l'ancien pont, ne change pas :

- reprend seul le contenu dont la session est dans le magasin, dès que son manifeste est revu, si c'est le
  PREMIER contenu VU par cette réception ; pareil après un redémarrage du processus ;
- dès qu'un contenu, même nouveau, a été offert ou reçu, tout autre est offert (`VQRX_OFFER_RESUMABLE` s'il est
  dans le magasin) et attend `vqrx_confirm` : rien ne démarre pendant qu'une question est posée, ni après un échec
  de reprise. La finalisation rend donc toujours le fichier qui vient de finir. (Un premier état laissait un
  contenu connu démarrer pendant l'offre d'un contenu nouveau : seconde relecture du 2026-12-30.) ;
- ne pas confirmer vaut refus pour cette réception, et n'efface rien : à la réception suivante, le contenu
  reprend. L'oubli durable passe par `vqrx_delete_session`, poignée détruite ;
- même contenu veut dire même manifeste, octet pour octet (son SHA-256 est l'identifiant de session) : taille,
  SHA-256, nom. Un fichier modifié ou renommé est un contenu nouveau, donc demandé ; l'ancienne session reste ;
- pas de durée de validité : l'application n'en a pas. L'accord vaut tant que la session est dans le magasin ;
- un contenu déjà publié revient aussitôt à `COMPLETE`, sans rien recevoir ;
- une reprise impossible (données illisibles, fichier publié retiré ou de taille changée) met le contenu en offre,
  et `vqrx_confirm` rend l'erreur (`VQ_E_IO`, `VQ_E_INSUFFICIENT_STORAGE`, `VQ_E_CORRUPT`) : supprimer la session
  pour recevoir de nouveau. L'hôte qui range le fichier ailleurs la supprime, comme l'application (`purgeSaved`) ;
- le budget disque, contrôlé à l'accord, ne l'est de nouveau que si les données de travail ont disparu (déjà vrai
  d'une reprise confirmée) ; la borne `max_file_size` l'est toujours.

Voir une offre ne vaut jamais accord : seul `vqrx_confirm`, ou le SHA-256 attendu, crée une session. Avec un
SHA-256 attendu, rien ne change : la reprise automatique n'est pas posée, car le moteur la fait sans lire ce
filtre. `resume` reste une clé refusée dans `advanced_json`.

**Accord après la finalisation.** `vqrx_confirm` y rend encore `VQ_OK` sans que rien ne soit reçu, comme en 3.4 :
l'interface publiée n'est pas changée, l'en-tête le dit. Le SDK Kotlin, lui, lève `E_INVALID_STATE`.

**Ce que cela coûte.** Un hôte ne voit plus d'offre pour un contenu repris : il lit le nom dans l'instantané
(`manifest`). La présence d'une session dans le magasin tient lieu d'accord : qui peut écrire dans ce dossier
peut en fabriquer un (`docs/security/THREAT_MODEL.md` § 4.3 et § 5). Magasin privé exigé.

**État.** TEST sous Windows avec MSVC (`rx/src/tests_abi35.rs` ; `tests/exemple_c.rs`, qui reprend dans un
autre processus) et sur la JVM d'un PC (`ResumeJvmTest`), images simulées. Les programmes C et l'en-tête de la
3.4 passent avec la bibliothèque 3.5. Sur un Galaxy S24+ (Android 17), le 2026-12-30, l'APK d'essai du SDK Kotlin
a chargé les bibliothèques 3.5 et repris une réception fermée : transfert simulé dans un seul processus, sans écran
ni caméra (`CHANGELOG.md`). Après un processus tué moins d'une seconde après la réception, l'accord était gardé, pas
les symboles : c'est la période d'écriture du moteur (ADR 0003), l'en-tête le dit. NOT RUN : Linux, macOS, iOS, vraies caméras. Rien de
publié sous ce numéro.

## Précision du 2026-12-31 : l'application Android passe au SDK

Depuis la révision `db0442a0` (MIG-10f), l'application Android du dépôt reçoit et émet par le SDK Kotlin, donc par
`libvorqalux_rx.so` et `libvorqalux_tx.so` ; la version publiée, 0.3.5, emploie encore l'ABI JNI 2. La décision 10 laissait
cette ABI en place jusqu'à la bascule. `libvq_ffi_tx.so` n'est plus embarquée ; `libvq_ffi.so` l'est encore, pour le profil P0, que
le SDK ne couvre pas, et pour les outils de débogage qui ouvrent en `accept: first`. L'ABI ne change pas. Essai sur
appareil : NOT RUN à cette date ; fait le 2027-01-01 sur un seul téléphone (Galaxy S24+), réception par la caméra, reprises et
émission d'un fichier (`apps/android/sdk/README.md`, « Essai avec une caméra »).
