# C et C++

Cette page parcourt les deux programmes C livrés avec l'interface : l'un émet un fichier sous
forme d'états, l'autre le reconstruit à partir de ces états. Les tests du projet les compilent
tous deux avec le compilateur C du poste et les exécutent. L'interface est expérimentale.

[Vue d'ensemble](index.md) · [Rust](rust.md) · C et C++ · [Android](android.md) · [Web](web.md) ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Où elle en est

Ce guide décrit l'ABI 3.5, celle des sources de la branche principale du dépôt. L'application
iPhone contient la 3.2 depuis la version 0.3.3, sur l'App Store depuis le 2026-12-24 ; sa version 0.3.2
contient la 3.0 (18 fonctions de réception). Dans le dépôt public, l'en-tête est en 3.2 à partir de
l'étiquette `windows-v0.3.2` (2026-12-23). Les deux bibliothèques sont publiées en archives pour Windows,
Linux et Mac Intel, en ABI 3.4, depuis le 2026-12-29 ([télécharger une archive](#télécharger-une-archive)). Les applications
Android, Windows, Linux et macOS n'emploient pas cette interface.

L'en-tête `crates/capi/include/vorqalux.h` déclare deux bibliothèques. `vorqalux_rx` exporte 25
fonctions préfixées `vqrx_`, `vorqalux_tx` en exporte 19 préfixées `vqtx_` ; aucun symbole n'est
exporté par les deux, si bien qu'une application peut n'embarquer qu'un sens. L'ABI est la 3.5 et
l'en-tête porte `VQ_ABI_EXPERIMENTAL 1` : tant que cette valeur n'est pas passée à 0, une version
mineure peut encore changer une signature ; un tel changement est annoncé par le numéro d'ABI et
dans le journal des versions. La 3.1 n'a fait qu'ajouter à la 3.0 : aucune signature ni structure
n'a changé, et un programme écrit pour la 3.0 qui demande `vqrx_check_abi(3, 0)` fonctionne tel
quel. Elle apporte les images YUYV (section « Recevoir »), la reconnaissance d'un texte ou d'un
lien reçu et l'identité du profil dans le JSON d'identité (sections du même nom, plus bas). Les
fonctions JNI que `vorqalux_rx` exporte pour la classe
Kotlin `com.vorqalux.sdk.internal.RxNative`, qui travaillent sur les mêmes poignées que les
fonctions `vqrx_`, font partie de la même ABI et suivent la même règle ([android.md](android.md)).

La 3.2 (2026-12-23) ne change aucune signature, aucune structure ni aucune macro hors
`VQ_ABI_MINOR`. En réception, trois choses qu'un hôte écrit pour la 3.1 peut voir changent :

- `symbols_needed` et `symbols_useful` de `vqrx_progress_info` ne comptent plus les zéros de
  bourrage que le récepteur connaît déjà : 1 symbole à réunir au lieu de 1024 pour un texte de
  55 octets. Leur égalité ne veut pas dire que le fichier est reçu : attendez que `state` vaille
  `VQRX_STATE_COMPLETE`. (`VQRX_PROGRESS_FINISHED` dit seulement que `vqrx_finalize` a été appelée,
  même si rien n'a été reçu.) Un hôte qui relève `state` de temps en temps peut manquer
  `VQRX_STATE_COMPLETE` : une pause ou l'offre d'un autre fichier peut le remplacer aussitôt dans
  ce champ, et l'offre peut y rester même après `vqrx_finalize`. Le moyen sûr de savoir est le
  résultat de `vqrx_finalize` (une seule fois : elle arrête la réception) : `VQRX_RESULT_PASS` dit que
  le fichier est publié et que son SHA-256 relu est égal au manifeste. Un hôte qui calcule lui-même 1024 symboles par morceau ne
  retrouve plus le même total.
- Un petit fichier peut être complet avant que 1024 symboles soient reçus.
- `host`, dans le JSON de `vqrx_classify_delivered`, est en minuscules ASCII. Les sources ont porté
  les deux formes sous le numéro 3.1 ; la 3.2 est le premier numéro qui le garantit.

Un programme qui demande la 3.0 ou la 3.1 reste accepté. Celui qui dépend de ces valeurs demande
`vqrx_check_abi(3, 2)`. Rien ne change à l'émission.

La 3.3 (2026-12-28) n'ajoute rien à l'interface C : une fonction JNI de plus dans `vorqalux_rx`,
`nativeClassifyDelivered`, pour le SDK Kotlin ([android.md](android.md)). Aucune fonction, structure,
valeur ni macro ne change hors `VQ_ABI_MINOR`. Un programme C qui demande `vqrx_check_abi(3, 2)`
fonctionne tel quel avec une bibliothèque 3.3. Elle a été essayée sous Windows avec MSVC et, sous Linux
x86_64 et sur un Mac Intel, par les contrôles des archives 3.3.0.

La 3.4 (2026-12-28) ajoute six fonctions de réception, `vqrx_source_config` et `vqrx_observation`
([plusieurs caméras et diagnostic](#plusieurs-caméras-et-diagnostic)) ; rien d'existant ne change, et un
programme compilé avec l'en-tête 3.3 fonctionne sans recompilation. Celui qui les emploie demande
`vqrx_check_abi(3, 4)`. Elle a été essayée sur des images simulées : sous Windows avec MSVC, sous Linux
(suite d'essais complète du dépôt : 1 412 essais réussis, 0 en échec) et sur un Mac Intel (essais de
l'interface : 58 en réception, 25 en émission). Non essayés pour la 3.4 : de vraies caméras, un appareil
Android, Apple Silicon, iOS.

La 3.5 (2026-12-30) n'est dans aucune archive publiée. Elle ajoute une valeur de consentement,
`VQRX_CONSENT_MANUAL_AUTO_RESUME`, décrite dans « Recevoir » ; rien d'existant ne change, et un programme de la
3.4 fonctionne sans recompilation. Celui qui emploie cette valeur demande `vqrx_check_abi(3, 5)`. Les essais
de l'interface C, sur des images simulées, n'ont été joués pour la 3.5 que sous Windows avec MSVC ; pour Android, voir
plus bas.

Seul le profil FF1 est exposé. Les essais de l'interface
passent sous Windows avec MSVC et sous Linux avec gcc et g++ 15, en `-Wall -Wextra -Werror` (53
essais réussis sur une machine Ubuntu le 2026-12-17, en 3.0). Les ajouts de la 3.1 ont été
essayés sous Windows avec MSVC et, le 2026-12-22, sous Linux avec gcc 15.2 (suite d'essais
complète du dépôt, programmes C de la 3.1 compris : 1094 essais réussis, 0 en échec, 20 ignorés à
la révision `a161265`). Non essayés pour la 3.1 : Clang sous Linux, la suite XCTest sous iOS, une
cible 32 bits, une vraie webcam en YUY2. La 3.2 a été essayée sous
Windows avec MSVC et sous Linux avec gcc 15.2. Le 2026-12-24, les essais de l'interface en version
3.2, programmes C compris, sont passés sur un Mac Intel sous macOS 10.15 avec clang 12 d'Apple
(TEST : 63 essais réussis, 0 en échec) ; l'interface C n'a pas été essayée sur Apple Silicon, et il n'y a pas d'archive
pour ces Mac. Les bibliothèques sont aussi
compilées pour iOS (arm64), en bibliothèque statique, par la chaîne qui construit l'application
iPhone, et cette application les emploie : la 3.2 depuis sa version 0.3.3, la 3.0 avant. Les essais
de l'interface n'y sont pas joués. Depuis le 2026-12-27, elles sont aussi construites pour Android
(arm64-v8a et x86_64) par `tools/build-android-sdk-libs.sh`, pour l'AAR du SDK Kotlin. Celles
d'arm64-v8a ont été chargées sur un téléphone (Galaxy S24+) par l'application d'essai de ce SDK, le 2026-12-30, puis
le 2026-12-31 avec l'AAR publié, pour un transfert simulé, sans caméra. Le 2027-01-01, l'application VORQALUX construite
depuis les sources les a employées avec la caméra d'un téléphone du même modèle ([android.md](android.md#essai-avec-une-caméra)) ;
x86_64 n'a pas été essayé sur un appareil.

Chaque crate de bibliothèque ne déclare qu'une bibliothèque dynamique (`cdylib`, dans
`crates/capi/rx/Cargo.toml` et `crates/capi/tx/Cargo.toml`), et c'est voulu : la bibliothèque
porte le nom de la crate de façade Rust (`vorqalux_rx`, `vorqalux_tx`), et aucune bibliothèque
Rust (`rlib`) de ce nom ne s'ajoute à celle de la façade. Sur l'iPhone, la seule forme
essayée est la bibliothèque statique que `tools/build-ios-libs.sh` construit pour l'application,
pré-liée par défaut ; sur le Mac, seulement la bibliothèque dynamique (`.dylib`), celle des essais et de l'archive. Un framework dynamique pour iOS ou macOS n'a jamais été construit ni
essayé.

Le C++ n'a rien en propre pour l'instant. L'en-tête porte les gardes `extern "C"` et s'inclut tel
quel depuis du C++.

## Construire et lancer les exemples

Depuis la racine du dépôt :

```sh
cargo build --release -p vorqalux-capi-rx -p vorqalux-capi-tx
cargo test -p vorqalux-capi-rx --test exemple_c -p vorqalux-capi-tx --test aller_retour_c
```

La première commande laisse `vorqalux_rx.dll` et `vorqalux_tx.dll`, avec leurs bibliothèques
d'importation `vorqalux_rx.dll.lib` et `vorqalux_tx.dll.lib`, dans le dossier release de votre
répertoire de construction Cargo ; sous Linux, ce sont `libvorqalux_rx.so` et
`libvorqalux_tx.so`. La seconde compile `crates/capi/examples/vqtx_emettre.c` et
`vqrx_recevoir.c` et les exécute. Le 2026-12-16 elle a donné 4 tests réussis : les états de
l'émetteur C sont relus par les récepteurs Rust et C, le récepteur C reconstruit le même fichier
que celui en Rust, n'accepte d'avance que le fichier dont on lui a donné le SHA-256, et ne reprend
une session interrompue qu'après un nouveau consentement, sauf avec `--reprise-auto` (depuis la 3.5).

Les deux programmes s'échangent les images par un petit format de fichier à eux, `vqframes` : les
8 octets `VQFRAMES`, largeur et hauteur en `uint32` petit-boutistes, puis les images 8 bits à la
suite. Une vraie application prend ses images à la caméra.

## Télécharger une archive

Pour lier un programme C sans le dépôt, prenez l'archive de votre système dans la release GitHub
`capi-v3.4.0`, publiée le 2026-12-29 ([page des versions](https://github.com/freeKC/VORQALUX/releases)). Son
fichier `SHA256SUMS` donne les empreintes.

| Archive | Système | Signature |
|---|---|---|
| `vorqalux-capi-3.4.0-windows-x64.zip` | Windows x64, avec le composant d'exécution Visual C++ de Microsoft | DLL signées (Authenticode) |
| `vorqalux-capi-3.4.0-linux-x86_64.tar.gz` | Linux x86_64, glibc 2.30 ou plus récente | non signée |
| `vorqalux-capi-3.4.0-macos-x86_64.tar.gz` | macOS 10.15 ou plus récent, Mac Intel | bibliothèques signées (Developer ID) et notarisées par Apple |

Chacune contient les deux bibliothèques, `vorqalux.h`, les deux exemples, un README en anglais qui donne
les commandes de compilation, la licence et les avis des composants tiers. Elle a été construite et
contrôlée sur son système, et les exemples compilés contre elle seule, hors du dépôt, sur une réception
simulée (TEST, sans caméra ni écran). L'interface reste expérimentale. Dans le numéro, les deux premiers
nombres sont ceux de l'ABI ; le troisième est le rang de l'archive pour cette ABI.

La release `capi-v3.3.0` reste en ligne. Un programme compilé avec son en-tête fonctionne sans changement
avec les bibliothèques 3.4.

## Construire une archive vous-même

Le script qui suit en construit une depuis les sources, pour la machine où vous êtes :

```sh
bash tools/build-capi-archive.sh --sortie DOSSIER
```

Elle contient les deux bibliothèques en version release, `vorqalux.h`, les deux exemples, un README
en anglais qui donne les commandes de compilation, la licence, les avis des composants tiers et un
fichier `SHA256SUMS`. Avant de l'écrire, le script la déplie hors du dépôt, contrôle son contenu et
les symboles exportés, puis compile les deux exemples contre elle seule et compare ce qu'ils reçoivent
et émettent à la référence du projet. Essayé sous Windows x64 avec MSVC le 2026-12-28 (TEST, images
simulées, sans caméra ni écran), et le même jour sous Linux x86_64, sur une distribution récente, et
sur un Mac Intel sous macOS 10.15. Il n'a pas été lancé sur Apple Silicon. Les bibliothèques ne sont pas
signées, sauf si vous donnez au script votre propre commande de signature (`--signer COMMANDE`, sous
Windows et macOS ; son en-tête dit comment elle est appelée). Celles de Windows demandent le composant
d'exécution Visual C++ de Microsoft (`VCRUNTIME140.dll`), qui n'est pas dans l'archive.

Sous Linux, l'archive demande la glibc de la machine qui l'a construite. L'option `--conteneur`
construit les bibliothèques dans un conteneur Debian 11 (avec podman), pour ne pas demander plus que la
glibc 2.31. Essayé le 2026-12-28 sur une machine Linux x86_64 : l'archive obtenue demande la glibc
2.30.

## Règles communes aux deux bibliothèques

Les poignées sont des `uint64_t` opaques, jamais réutilisées et marquées par sens : une poignée
d'émetteur passée à une fonction `vqrx_`, une valeur inventée ou une poignée détruite rend
`VQ_E_INVALID_HANDLE`, jamais un accès mémoire.

Chaque structure commence par `struct_size` ; employez les macros `*_INIT`. En entrée, la
bibliothèque accepte toute taille entre celle de la 3.0 et la sienne et complète de zéros ce qui
manque ; les octets au-delà de ce qu'elle connaît doivent être nuls, et tout champ `reserved` doit
valoir zéro. En sortie, elle écrit `min(struct_size, sa taille)` octets et met ce nombre dans
`struct_size`.

Les chaînes d'entrée sont en UTF-8, pointeur et longueur. Les chaînes de sortie s'obtiennent en
deux appels : un premier avec `cap = 0` pour lire `*needed`, une allocation, puis le vrai appel.
Les tampons que vous passez ne sont empruntés que le temps de l'appel.

Aucune panique ne franchit la frontière. Toute erreur interne, `VQ_E_INTERNAL`, ferme la poignée :
ensuite vient `VQ_E_CLOSED`, et seules restent permises la destruction (et `vqtx_halt` pour un
émetteur). `*_last_error_message` décrit la dernière erreur du fil appelant, en français ; un
succès ne l'efface pas, alors lisez-le juste après l'appel en échec, et testez le code, jamais le
texte.

Chaque fonction rend un `vq_status` : 0 en cas de succès, une valeur positive pour une
information, négative pour une erreur. Les valeurs ne changent jamais ; la table est dans
l'en-tête et dans [reference.md](reference.md).

Toutes les fonctions peuvent être appelées depuis n'importe quel fil. Celles-ci bloquent et
restent hors du fil de l'interface : `vqrx_open`, `vqrx_pause`, `vqrx_finalize`, `vqrx_destroy`,
`vqtx_prepare_file`, `vqtx_prepare_bytes`, `vqtx_start`, `vqtx_finish_json`, `vqtx_destroy`.

## Recevoir

Vérifier l'ABI, puis ouvrir un récepteur sur un dossier. `disk_budget` est obligatoire et vaut pour
chaque session (le fichier offert et ses données temporaires), pas pour tout le stockage. Le
consentement est manuel par défaut ; `VQRX_CONSENT_EXPECTED_SHA256` accepte d'avance le seul
fichier de ce SHA-256.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 3. Ouverture" to="s = vqrx_open(&cfg, &rx);" -->
```c
  /* 3. Ouverture : magasin, budget disque obligatoire, consentement. */
  cfg.storage_root = magasin;
  cfg.storage_root_len = strlen(magasin);
  cfg.disk_budget = (uint64_t)1 << 30;
  cfg.advanced_json = avance;
  cfg.advanced_json_len = strlen(avance);
  if (avec_sha) {
    cfg.consent = VQRX_CONSENT_EXPECTED_SHA256;
    memcpy(cfg.expected_sha256, attendu, 32);
  }
  s = vqrx_open(&cfg, &rx);
```

Puis soumettre les images. `vqrx_submit_frame` copie le plan Y et rend la main aussitôt, depuis
n'importe quel fil ; `VQ_E_QUEUE_FULL` signifie que cette image a été perdue et comptée, rien de
plus. Une image fait de 2 à 16384 pixels de côté et `pixel_format` dit comment la lire ; il n'y a
pas de champ de pas de pixel, le format le donne :

- `VQ_PIXEL_Y8` : un plan de luminance 8 bits, un octet par pixel, `row_stride` octets d'une
  ligne à la suivante (au moins `width`). Depuis une caméra NV12, passez le plan Y tel quel, avec
  son pas de ligne.
- `VQ_PIXEL_YUYV` (valeur 6, depuis la 3.1) : l'image YUY2 telle qu'une webcam la livre sous
  Windows ou Linux, luminance et couleur entrelacées (`Y0 U Y1 V`), deux octets par pixel.
  `width` doit être paire, `row_stride` vaut au moins `2 * width` et le tampon au moins
  `(height - 1) * row_stride + 2 * width` octets. La bibliothèque ne lit que les octets de
  luminance, qu'elle extrait pendant la copie qu'elle fait de toute façon : l'hôte n'a plus de
  plan Y8 à fabriquer. La même image donnée en YUYV ou en Y8 donne les mêmes états décodés et le
  même fichier (essai `tests_abi31` de `crates/capi/rx` et exemple C avec `--yuyv`). L'ordre des
  octets ne se voit pas dans l'image : une image UYVY (`U Y0 V Y1`) déclarée `VQ_PIXEL_YUYV` est
  acceptée, mais la bibliothèque lit alors la couleur comme luminance et rien n'est décodé, sans
  erreur. Passez seulement des images où la luminance occupe les octets pairs.

Tout autre `pixel_format`, une largeur impaire en YUYV ou un pas de ligne trop court rendent
`VQ_E_INVALID_ARGUMENT` ; un tampon trop court rend `VQ_E_BUFFER_TOO_SMALL`. Rien d'un fichier
offert n'est écrit avant
`vqrx_confirm`. Une session acceptée puis interrompue revient comme offre marquée
`VQRX_OFFER_RESUMABLE` et ne reprend qu'après un nouveau `vqrx_confirm` (ou si son SHA-256 est
celui attendu). Depuis la 3.5, `cfg.consent = VQRX_CONSENT_MANUAL_AUTO_RESUME` la fait reprendre sans offre
dès que son manifeste est revu, même dans un autre processus, si c'est le premier contenu que voit la réception ;
dès qu'un autre, même nouveau, a été offert ou reçu, il est offert et attend l'accord, comme tout contenu nouveau,
modifié ou renommé. Une reprise impossible est offerte aussi, et `vqrx_confirm` en rend l'erreur. L'accord vaut tant
que la session est dans le magasin : ne pas confirmer n'efface rien, `vqrx_delete_session` si. Placez le magasin là
où seule votre application écrit. Confirmez avant `vqrx_finalize` : ensuite, `vqrx_confirm` peut encore rendre
`VQ_OK`, mais plus rien n'est reçu. Avec `--interrompre N`, l'exemple s'arrête après N images sans finaliser : c'est
ainsi que les tests éprouvent ce chemin. Avec `--yuyv`, il soumet chaque image en YUYV, comme le
ferait une webcam YUY2.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 4. Images soumises" to="IMAGES %llu" -->
```c
  /* 4. Images soumises une à une ; l'offre est montrée, et acceptée seulement avec --oui. */
  while (fread(plan, 1, (size_t)w * h, f) == (size_t)w * h) {
    vqrx_frame fr = VQRX_FRAME_INIT;
    fr.present = VQRX_FRAME_HAS_TIMESTAMP | VQRX_FRAME_HAS_FRAME_NUMBER;
    fr.width = w;
    fr.height = h;
    fr.row_stride = w;
    fr.data = plan;
    fr.len = (size_t)w * h;
    if (yuyv) {
      /* Image YUY2 : Y0 U Y1 V ; la bibliothèque ne lit que la luminance (ABI 3.1). */
      size_t k;
      for (k = 0; k < (size_t)w * h; k++) {
        entrelace[2 * k] = plan[k];
        entrelace[2 * k + 1] = (uint8_t)((k & 1) != 0 ? 0x30 : 0xC0); /* couleur : sans effet */
      }
      fr.pixel_format = VQ_PIXEL_YUYV;
      fr.row_stride = 2 * w;
      fr.data = entrelace;
      fr.len = (size_t)w * h * 2;
    }
    fr.timestamp_ns = (int64_t)(numero * 8333333u); /* 120 images par seconde */
    fr.frame_number = numero++;
    s = vqrx_submit_frame(rx, &fr);
    if (s < 0 && s != VQ_E_QUEUE_FULL) {
      erreur("vqrx_submit_frame", s);
      break;
    }
    attendre_traitement(rx);
    if (!accord && !avec_sha) {
      vqrx_offer o = VQRX_OFFER_INIT;
      if (vqrx_pending_offer(rx, &o) == VQ_OK &&
          (oui || !offre_montree || memcmp(offre_vue, o.session_id, 32) != 0)) {
        char id[65], sha[65];
        memcpy(offre_vue, o.session_id, 32);
        offre_montree = 1;
        hex(o.session_id, 32, id);
        hex(o.file_sha256, 32, sha);
        printf("OFFRE nom=%s taille=%llu sha256=%s session=%s reprise=%d\n", o.name,
               (unsigned long long)o.file_size, sha, id, (o.flags & VQRX_OFFER_RESUMABLE) ? 1 : 0);
        if (oui) {
          s = vqrx_confirm(rx, o.session_id);
          if (s != VQ_OK) {
            erreur("vqrx_confirm", s);
          } else {
            printf("ACCORD session=%s (option --oui)\n", id);
            accord = 1;
          }
        }
      }
    }
    if (interrompre > 0 && numero >= interrompre) break;
  }
  fclose(f);
  if (interrompre > 0 && numero >= interrompre) {
    /* Arrêt sans finalisation : données rendues durables, magasin libéré. */
    free(plan);
    free(entrelace);
    printf("INTERROMPU %llu\n", (unsigned long long)numero);
    s = vqrx_destroy(rx);
    if (s != VQ_OK) erreur("vqrx_destroy", s);
    return 3;
  }
  free(plan);
  free(entrelace);
  printf("IMAGES %llu\n", (unsigned long long)numero);
```

`attendre_traitement` fait donner à l'exemple le même résultat sur un poste rapide ou lent. Une
caméra n'attend pas : elle laisse la file perdre des images.

`vqrx_finalize` bloque : il traite ce qui reste, publie le fichier s'il est complet et relit son
SHA-256 sur le disque. Il ne s'exécute qu'une fois ; les appels suivants rendent le même résultat,
ou la même erreur. Seul `VQRX_RESULT_PASS` veut dire que vous avez le fichier.

<!-- snippet: crates/capi/examples/vqrx_recevoir.c from="/* 5. Fin" to="s = vqrx_destroy(rx);" -->
```c
  /* 5. Fin : images restantes traitées, fichier publié s'il est complet, SHA-256 relu. */
  s = vqrx_finalize(rx, &res);
  if (s != VQ_OK) {
    erreur("vqrx_finalize", s);
  } else {
    char sha[65];
    size_t n = 0;
    char *chemin;
    hex(res.sha256, 32, sha);
    printf("RESULTAT statut=%u taille=%llu sha256=%s\n", (unsigned)res.status,
           (unsigned long long)res.file_size, sha);
    if (vqrx_final_path(rx, NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      chemin = (char *)malloc(n);
      if (chemin != NULL && vqrx_final_path(rx, chemin, n, &n) == VQ_OK) printf("FICHIER %s\n", chemin);
      free(chemin);
    }
    if (bilan != NULL && vqrx_result_json(rx, NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      char *json = (char *)malloc(n);
      FILE *b = fopen(bilan, "wb");
      if (json != NULL && b != NULL && vqrx_result_json(rx, json, n, &n) == VQ_OK) {
        fwrite(json, 1, n - 1, b);
      }
      if (b != NULL) fclose(b);
      free(json);
    }
    code = res.status == VQRX_RESULT_PASS ? 0 : 1;
  }

  /* 6. Fermeture : données durables, magasin libéré. */
  s = vqrx_destroy(rx);
```

## Plusieurs caméras et diagnostic

Depuis la 3.4, plusieurs caméras qui filment le même écran peuvent alimenter une seule réception.
`vqrx_declare_source` déclare une source (1 à 7 ; la 0 existe dès `vqrx_open` et reste celle de
`vqrx_submit_frame`), `vqrx_submit_source_frame` lui soumet une image, avec les mêmes formats et les mêmes
codes, et `vqrx_stop_source` l'arrête sans rien perdre de ce qu'elle a apporté. Une source inconnue ou arrêtée
rend `VQ_E_INVALID_STATE`. Chaque source prend des fils, dans la limite de `max_pipeline_threads`
(`advanced_json`). `vqrx_observation`, facultative, porte la génération de la capture, à changer quand la
caméra est rouverte, la pose et la sensibilité ISO ; ces deux dernières sont recopiées dans l'instantané, sans
effet sur la réception.

Dès que deux sources sont en marche, celle qui ne voit pas l'écran est mise en veille : après 60 images
traitées sans signal, une seule sur 10 est analysée et la soumission des autres rend `VQ_SKIPPED`, jusqu'au
retour du signal. La source 0 n'y est jamais mise, sauf si vous la déclarez avec `VQRX_STANDBY_ALLOWED` ;
`VQRX_STANDBY_EXEMPT` en protège une autre. Les seuils se règlent par `standby_after_frames` et
`standby_every` (`advanced_json`).

`vqrx_set_device_state` recopie dans l'instantané la température et la batterie que l'hôte a lues ; les champs
JSON admis et leurs unités sont dans l'en-tête, un champ inconnu est refusé.

`vqrx_start_trace` écrit cet instantané chaque seconde dans le fichier que vous donnez, jusqu'à
`vqrx_stop_trace`. Ce fichier est remplacé s'il existe, un lien symbolique est suivi : n'y passez pas un chemin
venu d'ailleurs. Une ligne fait de 11 à 23 Kio pour une ou deux sources ; la trace s'arrête d'elle-même à la borne
que vous donnez, 128 Mio par défaut. Elle ne contient aucun octet du contenu reçu, mais son nom, sa taille,
son SHA-256 et le chemin où il est publié. Une erreur d'écriture ferme la trace, jamais la réception ;
`vqrx_stop_trace` dit alors `VQ_E_IO`, et sinon si la borne a été atteinte. Le SHA-256 d'un très petit
contenu, un code par exemple, suffit à le retrouver par essais. Donnez un fichier différent à chaque récepteur.

Essayé avec deux sources sur des images simulées, l'une en Y8, l'autre en YUYV : même fichier, de même
SHA-256, qu'avec une seule. Jamais avec de vraies caméras.

## Reconnaître un texte ou un lien reçu

Depuis la 3.1, `vqrx_classify_delivered` dit si un fichier reçu et vérifié est un fichier
ordinaire, un petit texte ou un lien unique, selon la règle de l'ADR 0019
(`docs/adr/0019-textes-et-liens-partages.md`) : un nom en `.txt`, au plus 64 Kio d'UTF-8 valide,
et un lien si ce texte, blancs de tête et de fin retirés, n'est qu'une adresse `http` ou `https`
admise. C'est la fonction du cœur de réception qu'appelle déjà le pont JNI de l'application
Android, sans seconde implémentation.

<!-- snippet: crates/capi/include/vorqalux.h from="vq_status vqrx_classify_delivered(" to="char *buf, size_t cap, size_t *needed);" -->
```c
vq_status vqrx_classify_delivered(const char *name, size_t name_len,
                                  const uint8_t *data, size_t len,
                                  char *buf, size_t cap, size_t *needed);
```

Elle ne prend pas de poignée. Appelez-la après une finalisation `VQRX_RESULT_PASS`, avec le nom
assaini du fichier publié (champ `final_file.safe_name` de `vqrx_result_json`) et ses octets : le
fichier entier, ou ses `VQRX_DELIVERED_HEAD_BYTES` (65 537) premiers octets, qui suffisent.
Elle écrit, en deux appels comme les autres sorties, un JSON d'une ligne au schéma
`vorqalux-delivered-1` : `"kind":"file"` ; `"kind":"text"` avec `text`, le texte à copier ou
partager tel quel, et `display`, le rendu à montrer où les caractères de contrôle, invisibles et
de sens d'écriture sont remplacés par U+FFFD ; ou `"kind":"link"` avec `url`, la seule adresse à
montrer puis à ouvrir, et `host`, à montrer seul sur sa ligne. `host` est en minuscules ASCII
(`www.exampIe.com`, avec un I majuscule, se lirait `www.example.com`) ; `url` garde la casse reçue.
Tolérez des champs en plus et traitez un `kind` inconnu comme `file`.

Elle classe, rien de plus. Elle n'ouvre rien, ne lance rien, ne lit aucun fichier, ne touche pas
au réseau et ne résout aucun nom. Un `link` est une adresse conforme à la grammaire de la règle,
pas un avis sur la sûreté du site. N'ouvrez un lien que sur un geste de l'utilisateur et, dans ce
geste, rappelez la fonction sur l'adresse (un nom en `.txt`, les octets de l'adresse) pour
n'ouvrir que l'`url` rendue. Un nom qui n'est pas de l'UTF-8 ou un pointeur nul avec une longueur
rendent `VQ_E_INVALID_ARGUMENT`. Les 530 cas de la règle (130 vecteurs écrits à la main et 400
cas engendrés) sont rejoués par le point d'entrée C et par un programme C compilé en C et en
C++ : chaque réponse est celle de la fonction Rust, à l'octet.

## Identité des bibliothèques

`vqrx_engine_info_json` et `vqtx_engine_info_json` rendent l'identité de la bibliothèque :
`library`, `package`, `version`, `abi_major`, `abi_minor`, `experimental`, `direction`,
`profiles` et `accelerations`, plus `runtime` en réception, `txlog_format` et `clock` en émission.
La 3.1 y ajoute `profile_details`, sans rien retirer ni changer : un objet par profil de
`profiles`, avec son identifiant `id` (`"FF1"`), sa révision `revision` (`"H"` : la révision
FF1-H, qui n'a pas changé l'octet de version du bandeau) et `banner_version`, l'octet de version
de son bandeau en nombre (241, soit `0xF1`). Ces valeurs viennent des constantes du code du
profil.

```json
"profiles": ["FF1"],
"profile_details": [{"id": "FF1", "revision": "H", "banner_version": 241}]
```

## Envoyer

L'émetteur est tiré par l'hôte. Vous préparez un fichier, démarrez l'émission dans la zone dont
vous disposez, puis, à chaque rafraîchissement de votre écran, `vqtx_stage` écrit l'état suivant
dans votre tampon, `vqtx_commit` le rend montrable une fois que vous l'avez copié, et
`vqtx_on_vsync` dit s'il faut l'afficher maintenant. `vqtx_halt` arrête tout de suite, depuis
n'importe quel fil, et réveille un `vqtx_stage` en attente.

Appelez `vqtx_set_clock_anchor` une fois par processus, avant la première émission, avec
l'horloge monotone que vous passerez à `vqtx_on_vsync` ; le bilan de fin dit dans son champ
`clock_anchor` si elle a été posée.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 3. Démarrage dans la zone" to="(unsigned)info.hold, (unsigned)info.module);" -->
```c
  /* 3. Démarrage dans la zone : la bibliothèque décide la trame (taille, origine, module). */
  zone.width = largeur;
  zone.height = hauteur;
  zone.refresh_hz = hz;
  zone.mode_hz = hz;
  zone.label = "écran simulé";
  zone.label_len = strlen(zone.label);
  s = vqtx_start(tx, reglages, strlen(reglages), &zone, journal, strlen(journal), &info);
  if (s != VQ_OK) {
    erreur("vqtx_start", s);
    vqtx_destroy(tx);
    return 2;
  }
  printf("TRAME %ux%u origine=%u,%u tenue=%u module=%u\n", (unsigned)info.frame_width,
         (unsigned)info.frame_height, (unsigned)info.origin_x, (unsigned)info.origin_y,
         (unsigned)info.hold, (unsigned)info.module);
```

La bibliothèque choisit la trame dans votre zone et en rend la taille, l'origine dans la zone, la
tenue en rafraîchissements et le module. Dessinez la trame à cette origine, un pixel de trame par
pixel d'écran, et laissez le reste de la zone sombre. Passez la cadence mesurée, pas la nominale.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 4. Boucle de présentation" to="  fclose(out);" -->
```c
  /* 4. Boucle de présentation simulée : un tour par rafraîchissement. */
  while (montres < etats) {
    uint32_t issue = 0, action = 0, pret = 0;
    if (!reserve) {
      s = vqtx_stage(tx, attente, taille, VQ_PIXEL_Y8, 60000, &issue);
      if (s != VQ_OK) {
        erreur("vqtx_stage", s);
        break;
      }
      if (issue == VQTX_STAGE_STAGED) {
        s = vqtx_commit(tx, &pret);
        if (s != VQ_OK) {
          erreur("vqtx_commit", s);
          break;
        }
        reserve = pret != 0;
      } else if (issue != VQTX_STAGE_NOT_READY && issue != VQTX_STAGE_BUSY) {
        break; /* production finie ou arrêtée */
      }
    }
    s = vqtx_on_vsync(tx, t, &action);
    if (s != VQ_OK) {
      erreur("vqtx_on_vsync", s);
      break;
    }
    if (action == VQTX_VSYNC_SHOW) {
      uint8_t *x = affiche;
      affiche = attente;
      attente = x;
      reserve = 0;
      fwrite(affiche, 1, taille, out);
      montres++;
    } else if (action == VQTX_VSYNC_FINISHED || action == VQTX_VSYNC_STOPPED) {
      break;
    }
    t += (uint64_t)(1e9 / hz);
  }
  fclose(out);
```

`vqtx_stage` n'écrit votre tampon que s'il rend `VQTX_STAGE_STAGED`, et le laisse intact sinon :
le tampon n'a pas besoin d'être initialisé. Deux appels sur une même poignée sont sérialisés.
`vqtx_on_vsync` n'attend jamais un état ; `VQTX_VSYNC_UNDERFLOW` signifie que l'état reste affiché
un rafraîchissement de plus parce que le suivant n'était pas prêt.

<!-- snippet: crates/capi/examples/vqtx_emettre.c from="/* 5. Arrêt immédiat" to="ETATS %lu" -->
```c
  /* 5. Arrêt immédiat, puis bilan (attend la fin du pré-calcul). */
  vqtx_halt(tx);
  {
    size_t n = 0;
    if (vqtx_finish_json(tx, motif, strlen(motif), NULL, 0, &n) == VQ_E_BUFFER_TOO_SMALL) {
      char *bilan = (char *)malloc(n);
      if (bilan != NULL && vqtx_finish_json(tx, motif, strlen(motif), bilan, n, &n) == VQ_OK) {
        const char *horloge = strstr(bilan, "\"clock_anchor\":");
        printf("BILAN %.200s\n", bilan);
        if (horloge != NULL) printf("HORLOGE %.40s\n", horloge + strlen("\"clock_anchor\":"));
      }
      free(bilan);
    }
  }
  printf("ETATS %lu\n", montres);
```

## Points d'attention

Ce que vous avez alloué pour les sorties en deux appels se rend avec votre propre `free` ; la
bibliothèque ne vous confie jamais de mémoire à rendre. Elle ne dessine rien : l'avertissement de
scintillement et la commande d'arrêt sont à votre charge ([index.md](index.md)).

## Restent à venir

Une construction livrée pour macOS, une bibliothèque statique pour Apple livrée hors de
l'application iPhone (aujourd'hui produite par le script de construction de cette seule
application), et une fine couche C++ (propriétaires RAII des poignées).
