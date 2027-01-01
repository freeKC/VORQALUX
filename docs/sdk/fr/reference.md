# Référence : erreurs, états et événements

Retrouvez ici ce que veut dire une erreur Rust, un état du récepteur ou un code de l'interface C,
et quoi faire. Tout ce qui est listé existe dans le code le 2026-12-16 (crates en 0.3.0, interface
C en ABI 3.0 expérimentale ; l'ABI 3.1 du 2026-12-21, la 3.2 du 2026-12-23, la 3.3 et la 3.4 du 2026-12-28, la 3.5 du 2026-12-30 n'ont ajouté ni code
ni état).

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · [Android](android.md) ·
[Web](web.md) · [Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · Référence

Les erreurs Rust sont des énumérations sans code numérique, à messages français : comparez la
variante, jamais le texte. Les crates Rust n'ont pas d'API d'événements ; vous lisez états et
résultats après chaque appel. Une file d'événements portant l'identifiant de session est prévue
dans la conception du projet. Les seuls
numéros stables sont ceux de l'interface C.

## TxError, de vorqalux-tx

Rendue par `TxSession::open`, `TxSession::from_source`, `Ff1StateProducer::new`, `next_state` et le
diffuseur P0.

| Variante | Quand | Que faire |
|---|---|---|
| `Io(io::Error)` | le fichier ne peut pas être lu | montrer le message du système, laisser choisir un autre fichier |
| `NotAFile` | le chemin ne désigne pas un fichier ordinaire | demander un fichier |
| `SourceChanged(SourceChange)` | le fichier a changé après la préparation ; les récepteurs recevraient des données dont la preuve échoue | arrêter, préparer de nouveau |
| `Cancelled` | votre `AtomicBool` a été levé pendant la préparation | rien, c'est vous qui l'avez demandé |
| `Content(ContentError)` | autre erreur de préparation, par exemple un fichier trop gros pour le manifeste V1 | montrer le message |
| `Wire(WireError)` | un champ n'entre pas dans le format V1 | le signaler, si le fichier d'entrée était ordinaire |
| `Fountain(..)` | erreur du codeur fontaine ; son type n'est pas exporté | le signaler |
| `Sched(SchedError)` | paramètres d'ordonnancement refusés, ou état sauvegardé qui ne correspond pas | revoir les réglages |
| `Inconsistent(&str)` | préparation et manifeste en désaccord ; ne devrait jamais arriver | le signaler |
| `Config(&str)` | configuration refusée | la corriger |
| `PresentationOrder { last, got }` | P0 seulement : le compteur de présentation a reculé | passer un compteur monotone |
| `Halted(String)` | la session s'est arrêtée après une erreur et ne repart jamais d'elle-même | ouvrir une nouvelle session |
| `WorkerGone` | P0 seulement : le fil de pré-calcul est mort | recommencer, le signaler |
| `Fast(String)` | format ou bloc FF1 refusé, par exemple un code hors du jeu admis | revoir format et jeu de codes |

`TxSession::halted()` donne la raison une fois la session arrêtée.

Les réglages FF1 sont refusés par `ff1::FormatError` : `Code(u8)` (code réservé), `Module(u8)`,
`CellPx(u8)`, `ScreenOutOfRange { width, height }`, `ScreenTooSmall` (la trame demande au moins
84 modules de large et 30 de haut), `TooManyCells(u64)`, `NoBlock` (pas la place d'un bloc). Le
rendu refuse par `ff1::RenderError` : `BlockCount { expected, got }`, `Payload { block, error }`,
`Session` (drapeaux ou étiquette), `Format(FormatError)`, `Types` (sessions mêlées).
`ff1::ProgramError` refuse un programme de types d'états.

## RxError, de vorqalux-rx

Rendue par `Receiver::open`, `with_storage`, `confirm`, `poll`, `run_until_idle`, `finalize` et
`open_final_file`.

| Variante | Quand | Que faire |
|---|---|---|
| `Io { context, source }` | le stockage ne peut être ni lu ni écrit ; la session est suspendue | vérifier le disque |
| `InvalidLimits(&str)` | `Limits` incohérentes | prendre `Limits::default()` ou `ff1::ff1_limits` |
| `UnknownManifest` | `confirm` avec un manifeste qui n'attend rien | passer le `manifest_id` de `pending_manifest()` |
| `NoActiveSession` | `finalize` ou `open_final_file` avant toute session acceptée | confirmer d'abord un manifeste |
| `TagCollision` | deux manifestes différents de même étiquette ; les deux sessions sont suspendues | demander à l'utilisateur de s'éloigner d'un des écrans |
| `FileTooLarge { size, limit }` | taille annoncée au-dessus de `Limits::max_file_size` (100 Gio par défaut) ; refus avant toute allocation | prévenir l'utilisateur |
| `InsufficientStorage { needed, budget }` | pas assez de place dans le budget | libérer de la place ou relever le budget |
| `NotComplete { verified, total }` | `finalize` avant la vérification de tous les chunks | attendre `RxState::FinalVerify` |
| `FinalHashMismatch` | le SHA-256 du fichier reconstruit diffère du manifeste ; rien n'est publié | afficher une erreur, jeter les données |
| `OutOfMemory { chunks }` | l'état d'un très gros fichier ne tient pas en mémoire | prévenir l'utilisateur |
| `Corrupt(String)` | une session persistée est abîmée | supprimer son dossier |
| `Suspended(String)` | la session est suspendue, après une erreur d'entrée-sortie par exemple | montrer la raison |

`Ff1Ingest::ingest_block` rend `Padding`, `Accepted { .. }` ou `Refused(BlockRefusal)`, les refus
étant `Mire` (mire d'essai), `NoTag`, `Code(u8)` (code hors du jeu, par exemple un code
expérimental sous `Ff1CodeSet::Decided`), `Length`, `Kind(u8)`, `Esi(u32)` et `Chunk(u32)`.
`ingest_state` rend des compteurs (`StateIngest`), que `Ff1Ingest::stats()` additionne.

## États du récepteur

`Receiver::state()` rend un `RxState` ; l'interface C a la même liste en `VQRX_STATE_*`, plus
`LOST`.

| État | Sens |
|---|---|
| `Searching` | aucun manifeste encore |
| `ManifestPending` | des données arrivent et attendent dans un petit tampon, le manifeste n'est pas complet |
| `AwaitConfirmation` | un manifeste attend le consentement : lire `pending_manifest()`, puis `confirm` |
| `Receiving` | accepté, chunks en reconstruction |
| `FinalVerify` | tous les chunks vérifiés : appeler `finalize` |
| `Complete` | fichier publié |
| `Paused` | `pause()` a été appelé |
| `LowStorage` | le budget de stockage est épuisé, les nouveaux symboles sont refusés |
| `Error` | la session active est suspendue ; lire `snapshot().error` |

`Receiver::snapshot()` rend un `Progress` : état, erreur, manifeste, taille du fichier, octets
vérifiés, symboles nécessaires et utiles, comptes de chunks et carte bornée des chunks. Les octets
vérifiés n'avancent qu'à la vérification d'un chunk entier.

Les appels de plus bas niveau (`ingest_v1`, `ingest_symbol`, `ingest_manifest`) rendent un
`IngestOutcome`. Son `ManifestOutcome` vaut `Active`, `AwaitingConfirmation`, `Resumed`,
`OtherSessionActive`, `Collision`, `ResumeFailed` ou `Rejected(ManifestReject)`, le refus étant
`TagMismatch`, `Invalid` ou `TooLarge`. `SymbolOutcome` dit ce qu'il est advenu d'un symbole :
`Stored`, `Duplicate`, `Conflict`, `Buffered`, `RefusedLowStorage` et dix autres.

## Pipeline temps réel

`ff1::realtime::Ff1Realtime::submit` ne bloque jamais. Il rend `Accepted`, `RefusedQueueFull`
(l'image est perdue et comptée), `RefusedInvalid` ou `RefusedStopped`. Le pipeline publie
`RealtimeEvent::Frame`, `State`, et `Abandoned` quand un état est abandonné faute de place dans une
file (`AbandonCause::BeforeCalibration` ou `BeforeLdpc`). Côté émission, le `FramePipeline` de P0
rend `PipelineEvent::Frame`, `Pending` (remontrer l'image précédente), `Failed(TxError)` une fois,
et `Closed`.

## Codes de l'interface C

D'après `vorqalux.h`. Une valeur attribuée ne change plus. Zéro est un succès, une
valeur positive une information, une valeur négative une erreur.

| Code | Valeur | Sens |
|---|---|---|
| `VQ_OK` | 0 | succès |
| `VQ_NO_EVENT` | 1 | rien à rendre, par exemple aucune offre en attente |
| `VQ_SKIPPED` | 3 | image ignorée sans copie (source en veille) |
| `VQ_E_INVALID_HANDLE` | -1 | poignée inconnue, détruite ou inventée |
| `VQ_E_INVALID_ARGUMENT` | -2 | pointeur nul, chaîne non UTF-8, valeur hors bornes |
| `VQ_E_BUFFER_TOO_SMALL` | -3 | tampon de sortie (ou image) trop court ; `*needed` dit combien |
| `VQ_E_PAUSED` | -5 | réception en pause, image refusée et comptée |
| `VQ_E_CLOSED` | -6 | poignée fermée (finalisée, ou après `VQ_E_INTERNAL`) |
| `VQ_E_INTERNAL` | -8 | erreur interne, panique rattrapée |
| `VQ_E_QUEUE_FULL` | -9 | file d'entrée pleine, image perdue et comptée, non fatal |
| `VQ_E_INVALID_STATE` | -10 | appel hors de l'ordre prévu |
| `VQ_E_STORE_IN_USE` | -11 | stockage déjà ouvert par une autre poignée |
| `VQ_E_IO` | -12 | erreur d'entrée-sortie |
| `VQ_E_INVALID_CONFIG` | -13 | configuration refusée |
| `VQ_E_UNKNOWN_SESSION` | -14 | session inconnue |
| `VQ_E_FILE_TOO_LARGE` | -15 | fichier annoncé au-dessus de la limite |
| `VQ_E_INSUFFICIENT_STORAGE` | -16 | budget disque trop petit |
| `VQ_E_FINAL_HASH_MISMATCH` | -17 | SHA-256 du fichier reconstruit faux, rien de publié |
| `VQ_E_OUT_OF_MEMORY` | -18 | mémoire insuffisante |
| `VQ_E_CORRUPT` | -19 | session persistée abîmée |
| `VQ_E_ABI_MISMATCH` | -21 | versions de l'en-tête et de la bibliothèque différentes |
| `VQ_E_NOT_COMPLETE` | -22 | aucun fichier publié, réception incomplète |
| `VQ_E_NO_ACTIVE_SESSION` | -23 | aucune session acceptée |
| `VQ_E_TAG_COLLISION` | -24 | deux manifestes de même étiquette |
| `VQ_E_SUSPENDED` | -25 | session suspendue |
| `VQ_E_CANCELLED` | -28 | préparation annulée, ou émission arrêtée avant son départ |
| `VQ_E_EMISSION` | -29 | erreur de la session d'émission ou de son pré-calcul |

Réservés, jamais rendus pour l'instant : `VQ_IN_PROGRESS` (2), `VQ_E_BUSY` (-4),
`VQ_E_BACKLOG_FULL` (-7), `VQ_E_EXPERIMENTAL_DISABLED` (-20), `VQ_E_UNSUPPORTED_FAMILY` (-26),
`VQ_E_HALTED` (-27). Le résultat final d'une réception est un `vqrx_result` dont le `status` ne
vaut `VQRX_RESULT_PASS` (1) que si le fichier est publié et que son SHA-256 relu sur le disque
concorde.

## Codes des ponts Android internes

L'application Android publiée (0.3.5) n'emploie pas la table C ; ses deux bibliothèques JNI gardent leurs
propres codes (interface JNI version 2), dont la table C est partie. Les exceptions commencent par
un code entre crochets, comme `[INVALID_HANDLE]`, `[STORE_IN_USE]` ou `[FINAL_HASH_MISMATCH]`. Par
image, le pont de réception rend -1 à -10 ; -4, -7 et -9 signalent une image perdue et comptée. Le
pont d'émission (`libvq_ffi_tx.so`) ajoute `[CANCELLED]` et `[EMISSION]` et rend -1, -2, -3, -4 ou
-9 dans la boucle d'affichage. Certains de ces nombres n'ont pas le même sens dans la table C (-3,
-4, -9, -10) : ne mélangez pas les deux.
