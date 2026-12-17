# Notes de lecture : le code, vérifié fichier par fichier

Lot ETU-2, lecture du 2026-12-07, arbre de travail au commit `235f0fc` (dernier commit lu par
`git log`). Lecture seule : aucune compilation, aucune exécution du code du projet. Chaque fait
porte son fichier et ses lignes ; une recherche textuelle porte sa date et ses termes. Étiquette de
tout ce fichier : faits lus dans le code (ni MESURE ni TEST).

## C1. Format de jeu `vqlab-capture-1` (lecture et écriture sur PC)

| Fait | Fichier et lignes |
|---|---|
| Contrat du jeu : `meta.json` (écrit en dernier), `frames.jsonl`, `luma.raw` (plans Y concaténés, sans en-tête ni bourrage) ; `chroma.raw` facultatif | `apps/cli/src/capture.rs` l. 1-13 ; `lab/docs/FORMAT.md` l. 312-326 ; `lab/docs/CAPTURE_ANDROID.md` l. 42-49 |
| `meta.json` : champ `format` exigé égal à `vqlab-capture-1`, `width` et `height` exigés dans 1 à 16 384, plan ≤ 128 Mio ; `frame_count`, `fps_target`, `chroma` facultatifs ; champs supplémentaires tolérés | `apps/cli/src/capture.rs` l. 34-39, 132-183 |
| `frames.jsonl` : seul `index` est exigé ; `sensor_timestamp_ns`, `exposure_ns`, `iso`, `frame_duration_ns`, `rolling_shutter_skew_ns`, `luma_offset`, `dropped_before` lus, `null` = inconnu ; ligne de 64 Kio au plus | `apps/cli/src/capture.rs` l. 41-42, 61-82, 285-338 |
| `luma_offset` `null` = `index × plan` ; trou ou décalage aberrant détecté, image sautée ; jeu tronqué arrêté proprement | `apps/cli/src/capture.rs` l. 340-373 |
| Écrivain `CaptureWriter` (caméra synthétique) : `frames.jsonl` et `luma.raw` en flux, `meta.json` par fichier temporaire puis renommage ; écrit `iso` et `focus_distance` à `null`, `chroma` à faux, `device` « synthétique » | `apps/cli/src/capture.rs` l. 376-508 (l. 470, 473, 488-505) |
| Règle de `dropped_before` de l'application de capture du labo : `round(Δt / période) − 1`, période = `frame_duration_ns` rapporté, sinon nominale | `lab/docs/CAPTURE_ANDROID.md` l. 59-62 |
| Lecteur porté en trois copies (CLI, `devbench`, `labreplay`) | `SDK_ARCHITECTURE.md` § 4 (ligne `apps/cli` sources de rejeu) ; work/i0/audit_architecture.md (hors dépôt) § 4.5, duplication n° 4 |

## C2. Décodage hors ligne `vorqalux fast-decode`

| Fait | Fichier et lignes |
|---|---|
| Récepteur hors ligne FF1 d'un jeu `vqlab-capture-1` : lecture d'une image à la fois → `Ff1Receiver` → `Ff1Ingest` → `vq-rx` → fichier, SHA-256 relu | `apps/cli/src/fastdecode.rs` l. 1-8 |
| Horodatage qui recule ou saute de plus de 60 s : remplacé par une estimation et compté ; absent : estimé et compté | `apps/cli/src/fastdecode.rs` l. 18-20, 64, 1193-1216 |
| Période d'estimation : `1e9 / fps_target` si `fps_target` est dans ]0,1 ; 1000[, sinon 33 333 333 ns | `apps/cli/src/fastdecode.rs` l. 985-989 |
| `FrameInput` reçoit l'horodatage BRUT du jeu (`rec.sensor_timestamp_ns`) et `dropped_before` (0 si absent) | `apps/cli/src/fastdecode.rs` l. 1191, 1220-1227 |
| L'horodatage estimé `t` (remplaçant d'un horodatage absent, en recul ou en saut) ne sert qu'à la base de temps de la CLI (`last_t`, `t_first` : débit utile, progression) ; il n'est pas transmis au front | `apps/cli/src/fastdecode.rs` l. 1199-1219 (calcul de `t`), l. 1220-1223 (`ts: rec.sensor_timestamp_ns`) |
| Débit utile de fichier en temps capteur : octets ÷ (instant capteur du décodage complet − instant de la première image utile) | `apps/cli/src/fastdecode.rs` l. 22-28 |
| Sorties : `images.csv` (dont `echelle`, `rms_px`, `dropped_before`), `etats.csv` (dont `compteur`, `epoque`), `codes.csv`, `progression.csv`, résumés | `apps/cli/src/fastdecode.rs` l. 22-28, 663-672, 698 |
| `--resume` exige `--expect-sha256` ou `--tag` ; incompatible avec `--force` | `apps/cli/src/fastdecode.rs` l. 866-876 |
| Filtre de types du récepteur (`--types`) porté par `Ff1ReceiverConfig::types` | `apps/cli/src/fastdecode.rs` l. 977-983 ; `crates/fast/src/ff1/receiver.rs` l. 67-72 |
| `--realtime` : REJEU CADENCÉ d'un jeu enregistré dans `Ff1Realtime`, pas une source vivante | `apps/cli/src/fastrealtime.rs` l. 1-13 |
| `--realtime` refuse `--types`, `--skip-policy` et `--resume` | `apps/cli/src/cli.rs` l. 604-613 |
| Dossiers PNG ou PGM (`decode-frames`, `analyze-frames`) : chemin P0 | `apps/cli/src/framedir.rs` l. 1-15 |

## C3. Contrats d'image et sources

| Fait | Fichier et lignes |
|---|---|
| `WebcamSource` seulement annoncée ; variante `SourceKind::Webcam` | `crates/phy/src/frame.rs` l. 3-4, 35-46 |
| `CodecKind::Jpeg` « JPEG / MJPEG » ; origine d'horodatage (`SourceMonotonic`, `DeclaredCadence`) | `crates/phy/src/frame.rs` l. 61-87 |
| `FrameMeta` : `pixel_stride`, `row_stride`, pose, durée d'image, ISO, décalage de lecture, `codec_hint`, plage `SampleRange::Unknown` possible | `crates/phy/src/frame.rs` l. 113-152 |
| Trait `FrameSource`, `Capabilities` (tailles, cadences, plages de pose et d'ISO, horodatages mesurés ou non, profondeur de file) | `crates/phy/src/frame.rs` l. 378-443 |
| `FakeSource` (tests, « ne doit jamais servir à injecter une progression artificielle dans un chemin produit ») ; `ReplaySource` (PNG gris, horodatage dérivé d'une cadence déclarée) | `crates/phy/src/frame/fake.rs` l. 1-4 ; `crates/phy/src/frame/replay.rs` l. 1-12 |
| `FrameInput` du front FF1 : rang, horodatage, pertes déclarées, plan Y compact, largeur, hauteur (pas de pas de ligne) | `crates/fast/src/front.rs` l. 1039-1053 |
| `FramePlane` du pipeline temps réel : plan Y avec `row_stride`, sans `pixel_stride` | `crates/fast/src/ff1/realtime.rs` l. 189-206 |
| Aucune capture webcam : aucune occurrence de `y4m`, `ffmpeg`, `mjpeg`, `yuy2`, `yuyv`, `nv12` hors `crates/phy/src/frame.rs` l. 66 (commentaire) et d'un commentaire Kotlin du labo ; aucune occurrence de `media foundation`, `MediaCapture`, `v4l2`, `nokhwa` dans les `.rs` et `.toml` de `crates`, `apps`, `lab`, `tools` | recherche du 2026-12-07 (insensible à la casse) |

## C4. Ce que le front FF1 lit dans le flux d'images

| Fait | Fichier et lignes |
|---|---|
| Cadence d'états estimée par les horodatages et les compteurs de bandeau (pente lissée, bornée 1 à 120 états/s, mise à jour si Δt ≥ 0,1 s et ≤ 5 s) | `crates/fast/src/ff1/front.rs` l. 606-630, 1414 |
| Seule protection du front contre un horodatage hostile : un recul (ou un débordement) fait repartir l'origine de la pente ; aucun filtre de gigue | `crates/fast/src/ff1/front.rs` l. 609-612 |
| Valeur avant estimation : 15 états/s | `crates/fast/src/ff1/mod.rs` l. 133 |
| Référence de l'image précédente : horodatages, écart de rangs plus pertes déclarées, cadence estimée | `crates/fast/src/ff1/front.rs` l. 1444-1456 |
| Bandeau : 256 bits en 64 × 4 cellules de M × M, répété en haut et en bas ; compteur d'état u32 tiré au hasard au démarrage de l'émetteur ; étiquette du manifeste | `crates/fast/src/ff1/banner.rs` l. 1-14 |
| Pipeline temps réel : entrée qui ne bloque jamais (image refusée si la file est pleine), F fils de front, 1 d'étalonnage, L fils LDPC ; événements `Frame`, `State`, `Abandoned` | `crates/fast/src/ff1/realtime.rs` l. 1-28, 300-307 |
| Sessions à types mêlés et politique de saut héritées par le pipeline | `crates/fast/src/ff1/realtime.rs` l. 75-82 |

## C5. Ce que la démodulation P0 lit

| Fait | Fichier et lignes |
|---|---|
| Entrée `FrameMeta` validée, copie compacte seulement si `pixel_stride ≠ 1` ou profondeur ≠ 8 bits ; chaque image démodulée seule (marqueurs, homographie, photométrie, tuiles, RS et CRC) | `crates/phy/src/demod.rs` l. 1-22 |
| Grille 208 × 112 macro-cellules, 2 × 2 sous-cellules ; canevas mis à l'échelle par le plus grand facteur entier qui tient dans l'écran | `crates/phy/src/profile.rs` l. 36-45 ; `crates/phy/src/srgb.rs` l. 105-125 ; `crates/phy/src/modulator.rs` l. 281 |

## C6. Session rapide native réutilisable sur PC

| Fait | Fichier et lignes |
|---|---|
| `FastSession` : `Ff1Realtime` + `Ff1Ingest` → `vq_rx::Receiver` persistant, reprise après arrêt, SHA-256 final, « en Rust pur (aucun JNI, aucun `unsafe`) », piloté par les tests et l'exemple `vq_ffi_fast_replay` sur PC | `crates/ffi/src/session/fast/mod.rs` l. 1-4 |
| Une session interrompue (`close`) est reprise par une nouvelle session sur le même magasin dès que son manifeste réapparaît | `crates/ffi/src/session/fast/mod.rs` l. 32-38 |
| `FastFrame` : `pixel_stride` 1 seulement ; refus (`InvalidArgument`) sinon | `crates/ffi/src/session/fast/mod.rs` l. 183-200, 590-598 |
| `create` : bail exclusif sur le magasin, `Receiver::open`, démarrage du pipeline | `crates/ffi/src/session/fast/mod.rs` l. 472-476 |
| `submit` transmet au pipeline l'horodatage de `FastFrame` tel quel (`ts: f.timestamp_ns`), sans contrôle de monotonie ni estimation | `crates/ffi/src/session/fast/mod.rs` l. 617 |
| Crochet de démarrage des fils du pipeline (`on_thread_start`, épinglage, priorité) dans `RealtimeConfig` | `crates/fast/src/ff1/realtime.rs` l. 133-136 |
| Le bail du magasin est une liste statique du processus : il n'empêche pas un AUTRE processus d'ouvrir le même magasin | `crates/ffi/src/session/store.rs` l. 29-45 |
| Configuration JSON : aucune option de types (aucune occurrence de « types » dans `config.rs`, recherche du 2026-12-07) ; consentement `manual` ou `first` | `crates/ffi/src/session/fast/config.rs` l. 24 |
| Ligne d'état hachée dans une empreinte, pas de journal par état | `crates/ffi/src/session/fast/ingest.rs` l. 155-173 |
| Trace JSONL : événements et ligne `progress` | `crates/ffi/src/session/fast/ingest.rs` l. 866-894 |
| Rejeu d'un jeu à travers `FastSession` : `vq_ffi_fast_replay` (`--speed`, `--free`, `--resume`, empreintes attendues) | `crates/ffi/examples/vq_ffi_fast_replay.rs` l. 1-24 |
| Épinglage des fils : Android et Linux seulement dans `vq-ffi` | `crates/ffi/src/affinity.rs` l. 45-63 |
| Épinglage Windows (`SetThreadGroupAffinity`) dans le module système de la CLI, seul module où `unsafe` est permis | `apps/cli/src/lib.rs` l. 19-21 ; `apps/cli/src/affinity.rs` l. 33, 568-569, 649 |
| `vq-ffi` dépend de `jni` 0.22.4 sans fonctionnalités par défaut, `libc` seulement sous Unix | `crates/ffi/Cargo.toml` l. 20-38 |
| Enregistreur d'images PGM (`framedump`) : session P0 seulement | `crates/ffi/src/session/mod.rs` l. 28, 60, 159 ; `crates/ffi/src/session/framedump.rs` l. 1-21 |

## C7. Récepteur persistant `vq-rx`

| Fait | Fichier et lignes |
|---|---|
| Une session active par `Receiver` | `crates/rx/src/receiver.rs` l. 154 |
| `Receiver::open` inventorie les sessions persistées, rechargées quand leur manifeste est revu | `crates/rx/src/receiver.rs` l. 164-168 |
| Reprise explicite `resume_session` | `crates/rx/src/receiver.rs` l. 602-605 |
| Un chunk VERIFIED n'est jamais perdu (journal écrit après `fsync`) | `crates/rx/src/lib.rs` l. 8-12 |

## C8. Côté Android, ce qui n'a pas d'équivalent sur PC

| Fait | Fichier et lignes |
|---|---|
| Plan de capture FF1 : 3840 × 2160 à 30 i/s, pose et ISO manuels exigés, refus motivé sinon | `apps/android/app/src/main/java/com/vorqalux/receiver/camera/FastCameraPlan.kt` l. 83-108 |
| Réglages par défaut : pose 8 ms, ISO 110, chauffe automatique 1 500 ms puis verrouillage | même fichier, l. 6-30 |
| Horodatage `SENSOR_TIMESTAMP`, numéro d'image, pertes déduites d'un écart d'horodatage, remise du plan Y avec pas de ligne et de pixel | `apps/android/app/src/main/java/com/vorqalux/receiver/camera/FastCamera.kt` l. 48-50, 477-479, 584-587 |
| Régulation de la pose (plafond, secteur 50/60 Hz, luminance du plan Y) | `apps/android/app/src/main/java/com/vorqalux/receiver/camera/ExposureCap.kt` l. 11-20 |
| Huit fichiers de caméra (2 755 lignes) : source Camera2, sondes, modes, politique de commande, pose, plan rapide | `apps/android/app/src/main/java/com/vorqalux/receiver/camera/` (compte de lignes du 2026-12-07) |

## C9. Contraintes de dépôt pour un futur outil

| Fait | Fichier et lignes |
|---|---|
| Membres du workspace : `crates/*` listées, `apps/cli`, `apps/desktop` ; `unsafe_code = "deny"` au niveau du workspace | `Cargo.toml` l. 1-24 |
| `windows-sys` 0.61.2 (MIT OR Apache-2.0) déjà épinglé pour l'émetteur ; `windows` 0.62.2 résolu dans le verrou | `apps/desktop/Cargo.toml` l. 14-20, 55-67 ; `Cargo.lock` l. 2601-2602 |
| Empreinte du registre gelé de la séance G : `Cargo.toml`, `Cargo.lock`, `crates`, `apps/cli`, `apps/desktop`, `lab/tools`, `lab/campaigns/seanceG`, `docs/reports/data/g_seance` et trois autres chemins | `docs/reports/data/g_seance/geler_registre_G.py` l. 68-69, 665-675 |
| Journal de l'émetteur FF1 : instants en nanosecondes de l'horloge monotone, base `QueryPerformanceCounter` | `apps/desktop/src/fast_log.rs` l. 17-20 ; `apps/desktop/src/win32.rs` l. 202-210 |
