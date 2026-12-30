/*
 * vqrx_recevoir.c : exemple de RÉCEPTION par l'interface C de VORQALUX (vorqalux.h, préfixe vqrx_).
 *
 * Lit une suite d'images de luminance (fichier « vqframes », voir plus bas), les soumet une à une
 * comme le ferait le fil d'une caméra, montre le fichier offert par l'émetteur, ne l'accepte
 * qu'avec l'accord explicite de l'opérateur (option --oui) ou si son SHA-256 est celui attendu
 * (option --sha256), puis finalise : le fichier reconstruit est publié dans le magasin.
 *
 *   vqrx_recevoir IMAGES MAGASIN [--oui] [--reprise-auto] [--sha256 HEX64] [--json BILAN.json]
 *                 [--interrompre N] [--yuyv]
 *
 * --yuyv : soumet chaque image comme le ferait une webcam YUY2 (VQ_PIXEL_YUYV, ABI 3.1) : la
 * luminance entrelacée avec des octets de couleur (Y0 U Y1 V), sans extraction par l'hôte. La
 * réception est la même qu'en Y8.
 *
 * --interrompre N : après N images, ferme la réception sans la finaliser (comme une application
 * arrêtée) ; la session acceptée reste dans le magasin et ne reprendra, à la prochaine ouverture,
 * qu'avec un nouvel accord (offre marquée reprise=1), ou d'elle-même avec --reprise-auto.
 *
 * --reprise-auto : un contenu déjà accepté dans ce magasin reprend sans nouvel accord
 * (VQRX_CONSENT_MANUAL_AUTO_RESUME, ABI 3.5) ; un contenu nouveau demande toujours --oui.
 *
 * Fichier « vqframes » : 8 octets "VQFRAMES", largeur et hauteur (uint32 petit-boutistes), puis
 * des images de largeur × hauteur octets (Y8) jusqu'à la fin du fichier. Les images d'un vrai
 * appareil viennent de sa caméra ; ce format ne sert qu'aux exemples et aux essais.
 *
 * Code de retour : 0 si le fichier est reçu et vérifié (VQRX_RESULT_PASS), 1 sinon, 2 sur erreur
 * d'usage ou d'entrée, 3 après --interrompre.
 */
/* nanosleep est une fonction POSIX : en C11 strict (-std=c11), elle n'est déclarée que si la
   macro de fonctionnalité est posée avant le premier #include. */
#if !defined(_WIN32) && !defined(_POSIX_C_SOURCE)
#define _POSIX_C_SOURCE 200809L
#endif
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "vorqalux.h"

#ifdef _WIN32
#include <windows.h>
static void attendre_ms(unsigned ms) { Sleep(ms); }
#else
#include <time.h>
static void attendre_ms(unsigned ms) {
  struct timespec t;
  t.tv_sec = ms / 1000;
  t.tv_nsec = (long)(ms % 1000) * 1000000L;
  nanosleep(&t, NULL);
}
#endif

/* Message de la dernière erreur de ce fil (appel en deux temps). */
static void erreur(const char *quoi, vq_status s) {
  size_t n = 0;
  char *m;
  vqrx_last_error_message(NULL, 0, &n);
  m = (char *)malloc(n);
  if (m != NULL && vqrx_last_error_message(m, n, &n) == VQ_OK) {
    fprintf(stderr, "%s : code %d : %s\n", quoi, (int)s, m);
  } else {
    fprintf(stderr, "%s : code %d\n", quoi, (int)s);
  }
  free(m);
}

static void hex(const uint8_t *b, size_t n, char *out) {
  static const char d[] = "0123456789abcdef";
  size_t i;
  for (i = 0; i < n; i++) {
    out[2 * i] = d[b[i] >> 4];
    out[2 * i + 1] = d[b[i] & 15];
  }
  out[2 * n] = '\0';
}

static int lire_hex32(const char *s, uint8_t out[32]) {
  size_t i;
  if (strlen(s) != 64) return 0;
  for (i = 0; i < 32; i++) {
    unsigned v;
    if (sscanf(s + 2 * i, "%2x", &v) != 1) return 0;
    out[i] = (uint8_t)v;
  }
  return 1;
}

static uint32_t lire_u32(const unsigned char *p) {
  return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

/* Attend que les images acceptées aient été traitées par le pipeline (au plus 60 s). Cadence
   choisie par l'exemple pour que le résultat ne dépende pas de la vitesse du poste ; une caméra
   réelle n'attend pas : une image en trop est refusée (VQ_E_QUEUE_FULL) et comptée. */
static void attendre_traitement(vqrx_receiver rx) {
  int i;
  for (i = 0; i < 30000; i++) {
    vqrx_progress_info p = VQRX_PROGRESS_INFO_INIT;
    if (vqrx_progress(rx, &p) != VQ_OK || p.frames_processed >= p.frames_accepted) return;
    attendre_ms(2);
  }
}

int main(int argc, char **argv) {
  const char *images, *magasin, *bilan = NULL;
  int oui = 0, i, code = 1;
  unsigned long interrompre = 0;
  uint8_t attendu[32];
  int avec_sha = 0;
  FILE *f;
  unsigned char tete[16];
  uint32_t w, h;
  uint8_t *plan;
  uint8_t *entrelace = NULL;
  int yuyv = 0;
  vqrx_config cfg = VQRX_CONFIG_INIT;
  vqrx_receiver rx = 0;
  vq_status s;
  uint64_t numero = 0;
  int accord = 0;
  uint8_t offre_vue[32];
  int offre_montree = 0;
  vqrx_result res = VQRX_RESULT_INIT;
  /* Réglages avancés : file d'entrée large et dégradation coupée (l'exemple veut un résultat
     reproductible), empreintes du décodage (comparaison avec la même réception en Rust). */
  static const char avance[] = "{\"input_queue\": 4096, \"degrade\": false, \"fingerprint\": true}";

  if (argc < 3) {
    fprintf(stderr, "usage : %s IMAGES MAGASIN [--oui] [--reprise-auto] [--sha256 HEX64] [--json BILAN] [--yuyv]\n", argv[0]);
    return 2;
  }
  images = argv[1];
  magasin = argv[2];
  for (i = 3; i < argc; i++) {
    if (strcmp(argv[i], "--oui") == 0) {
      oui = 1;
    } else if (strcmp(argv[i], "--reprise-auto") == 0) {
      cfg.consent = VQRX_CONSENT_MANUAL_AUTO_RESUME;
    } else if (strcmp(argv[i], "--sha256") == 0 && i + 1 < argc && lire_hex32(argv[i + 1], attendu)) {
      avec_sha = 1;
      i++;
    } else if (strcmp(argv[i], "--json") == 0 && i + 1 < argc) {
      bilan = argv[++i];
    } else if (strcmp(argv[i], "--interrompre") == 0 && i + 1 < argc && sscanf(argv[i + 1], "%lu", &interrompre) == 1) {
      i++;
    } else if (strcmp(argv[i], "--yuyv") == 0) {
      yuyv = 1;
    } else {
      fprintf(stderr, "option inconnue : %s\n", argv[i]);
      return 2;
    }
  }

  /* 1. Version : en-tête et bibliothèque doivent s'accorder. */
  s = vqrx_check_abi(VQ_ABI_MAJOR, VQ_ABI_MINOR);
  if (s != VQ_OK) {
    erreur("vqrx_check_abi", s);
    return 2;
  }

  /* 2. Images. */
  f = fopen(images, "rb");
  if (f == NULL || fread(tete, 1, 16, f) != 16 || memcmp(tete, "VQFRAMES", 8) != 0) {
    fprintf(stderr, "%s : fichier vqframes illisible\n", images);
    if (f != NULL) fclose(f);
    return 2;
  }
  w = lire_u32(tete + 8);
  h = lire_u32(tete + 12);
  /* Dimensions bornées (16384, limite du moteur) : (size_t)w * h ne déborde pas, même sur 32 bits. */
  if (w == 0 || h == 0 || w > 16384 || h > 16384) {
    fprintf(stderr, "%s : dimensions %ux%u hors de 1..16384\n", images, (unsigned)w, (unsigned)h);
    fclose(f);
    return 2;
  }
  if (yuyv && w % 2 != 0) {
    fprintf(stderr, "%s : largeur %u impaire, impossible en YUYV (deux pixels par groupe Y0 U Y1 V)\n",
            images, (unsigned)w);
    fclose(f);
    return 2;
  }
  plan = (uint8_t *)malloc((size_t)w * h);
  if (yuyv) entrelace = (uint8_t *)malloc((size_t)w * h * 2);
  if (plan == NULL || (yuyv && entrelace == NULL)) {
    free(plan);
    fclose(f);
    return 2;
  }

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
  if (s != VQ_OK) {
    erreur("vqrx_open", s);
    free(plan);
    free(entrelace);
    fclose(f);
    return 2;
  }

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
  if (s != VQ_OK) erreur("vqrx_destroy", s);
  return code;
}
