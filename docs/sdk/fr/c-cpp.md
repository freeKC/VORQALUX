# C et C++

Cette page parcourt les deux programmes C livrés avec l'interface : l'un émet un fichier sous
forme d'états, l'autre le reconstruit à partir de ces états. Les tests du projet les compilent
tous deux avec le compilateur C du poste et les exécutent. L'interface est expérimentale.

[Vue d'ensemble](index.md) · [Rust](rust.md) · C et C++ · [Android](android.md) · [Web](web.md) ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Où elle en est

L'en-tête `crates/capi/include/vorqalux.h` déclare deux bibliothèques. `vorqalux_rx` exporte 18
fonctions préfixées `vqrx_`, `vorqalux_tx` en exporte 19 préfixées `vqtx_` ; aucun symbole n'est
exporté par les deux, si bien qu'une application peut n'embarquer qu'un sens. L'ABI est la 3.0 et
l'en-tête porte `VQ_ABI_EXPERIMENTAL 1` : tant que cette valeur n'est pas passée à 0, une version
mineure peut encore changer une signature. Un tel changement est annoncé par le numéro
d'ABI et dans le journal des versions. Les fonctions JNI que `vorqalux_rx` exporte pour la classe
Kotlin `com.vorqalux.sdk.internal.RxNative`, qui travaillent sur les mêmes poignées que les
fonctions `vqrx_`, font partie de la même ABI et suivent la même règle ([android.md](android.md)). Seul le profil FF1 est exposé. Les essais de l'interface
passent sous Windows avec MSVC et sous Linux avec gcc et g++ 15, en `-Wall -Wextra -Werror` (53
essais réussis sur une machine Ubuntu le 2026-12-17). Les bibliothèques sont aussi compilées pour
iOS (arm64), en bibliothèque statique, par la chaîne qui construit l'application iPhone, et cette
application les emploie. Elles n'ont pas encore été construites pour Android ni pour macOS.

Chaque crate de bibliothèque ne déclare qu'une bibliothèque dynamique (`cdylib`, dans
`crates/capi/rx/Cargo.toml` et `crates/capi/tx/Cargo.toml`), et c'est voulu : la bibliothèque
porte le nom de la crate de façade Rust (`vorqalux_rx`, `vorqalux_tx`), et aucune bibliothèque
Rust (`rlib`) de ce nom ne s'ajoute à celle de la façade. Sur les systèmes d'Apple, la seule forme
essayée est la bibliothèque statique que `tools/build-ios-libs.sh` construit pour l'application
iPhone, pré-liée par défaut. Un framework dynamique pour iOS ou macOS n'a jamais été construit ni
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
une session interrompue qu'après un nouveau consentement.

Les deux programmes s'échangent les images par un petit format de fichier à eux, `vqframes` : les
8 octets `VQFRAMES`, largeur et hauteur en `uint32` petit-boutistes, puis les images 8 bits à la
suite. Une vraie application prend ses images à la caméra.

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
plus. Une image fait de 2 à 16384 pixels de côté. En ABI 3.0, une image est un plan de luminance
8 bits et rien d'autre (`VQ_PIXEL_Y8`) : un octet par pixel, `row_stride` octets d'une ligne à la
suivante (au moins `width`), et aucun champ de pas de pixel. Tout autre `pixel_format` rend
`VQ_E_INVALID_ARGUMENT`. Depuis une caméra NV12, passez le plan Y tel quel, avec son pas de ligne.
Depuis du YUY2, où luminance et couleur sont entrelacées, extrayez la luminance en un plan Y8 avant
l'appel ; l'application Windows de VORQALUX fait de même avant de confier les images de sa webcam
à son récepteur. Rien d'un fichier offert n'est écrit avant
`vqrx_confirm`. Une session acceptée puis interrompue revient comme offre marquée
`VQRX_OFFER_RESUMABLE` et ne reprend qu'après un nouveau `vqrx_confirm` (ou si son SHA-256 est
celui attendu). Avec `--interrompre N`, l'exemple s'arrête après N images sans finaliser : c'est
ainsi que les tests éprouvent ce chemin.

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
    printf("INTERROMPU %llu\n", (unsigned long long)numero);
    s = vqrx_destroy(rx);
    if (s != VQ_OK) erreur("vqrx_destroy", s);
    return 3;
  }
  free(plan);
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

Les constructions Android et macOS, une bibliothèque statique pour Apple livrée hors de
l'application iPhone (aujourd'hui produite par le script de construction de cette seule
application), et une fine couche C++ (propriétaires RAII des poignées).
