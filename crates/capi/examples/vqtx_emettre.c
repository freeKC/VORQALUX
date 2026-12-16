/*
 * vqtx_emettre.c : exemple d'ÉMISSION par l'interface C de VORQALUX (vorqalux.h, préfixe vqtx_).
 *
 * Prépare un fichier, démarre l'émission dans une zone de largeur × hauteur pixels à une cadence
 * donnée, puis simule l'écran : à chaque rafraîchissement, l'état suivant est écrit dans un tampon
 * (vqtx_stage), rendu montrable (vqtx_commit), et affiché quand vqtx_on_vsync le demande. Au lieu
 * d'un écran, chaque état montré est ajouté au fichier d'images « vqframes » (même format que
 * l'exemple de réception, qui peut le relire). Un vrai hôte copie le tampon dans sa texture
 * d'affichage et appelle vqtx_on_vsync depuis sa synchronisation verticale.
 *
 *   vqtx_emettre FICHIER IMAGES [--zone LxH] [--hz F] [--etats N] [--reglages JSON] [--journal F]
 *
 * Défauts : zone 1280x800, 120 Hz, 200 états, réglages par défaut de la bibliothèque.
 * Code de retour : 0 si N états ont été montrés, 1 sinon, 2 sur erreur d'usage ou d'entrée.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "vorqalux.h"

static void erreur(const char *quoi, vq_status s) {
  size_t n = 0;
  char *m;
  vqtx_last_error_message(NULL, 0, &n);
  m = (char *)malloc(n);
  if (m != NULL && vqtx_last_error_message(m, n, &n) == VQ_OK) {
    fprintf(stderr, "%s : code %d : %s\n", quoi, (int)s, m);
  } else {
    fprintf(stderr, "%s : code %d\n", quoi, (int)s);
  }
  free(m);
}

static void ecrire_u32(FILE *f, uint32_t v) {
  unsigned char b[4];
  b[0] = (unsigned char)(v & 0xFF);
  b[1] = (unsigned char)((v >> 8) & 0xFF);
  b[2] = (unsigned char)((v >> 16) & 0xFF);
  b[3] = (unsigned char)((v >> 24) & 0xFF);
  fwrite(b, 1, 4, f);
}

int main(int argc, char **argv) {
  const char *fichier, *images, *reglages = "", *journal = "";
  unsigned largeur = 1280, hauteur = 800;
  double hz = 120.0;
  unsigned long etats = 200, montres = 0;
  int i, code = 1;
  vqtx_sender tx = 0;
  vq_status s;
  vqtx_prepared prep = VQTX_PREPARED_INIT;
  vqtx_surface zone = VQTX_SURFACE_INIT;
  vqtx_start_info info = VQTX_START_INFO_INIT;
  uint8_t *attente = NULL, *affiche = NULL;
  size_t taille;
  uint64_t t;
  int reserve = 0;
  FILE *out;
  static const char motif[] = "fin de l'exemple";

  if (argc < 3) {
    fprintf(stderr, "usage : %s FICHIER IMAGES [--zone LxH] [--hz F] [--etats N] [--reglages JSON] [--journal F]\n", argv[0]);
    return 2;
  }
  fichier = argv[1];
  images = argv[2];
  for (i = 3; i + 1 < argc; i += 2) {
    if (strcmp(argv[i], "--zone") == 0 && sscanf(argv[i + 1], "%ux%u", &largeur, &hauteur) == 2) continue;
    if (strcmp(argv[i], "--hz") == 0 && sscanf(argv[i + 1], "%lf", &hz) == 1) continue;
    if (strcmp(argv[i], "--etats") == 0 && sscanf(argv[i + 1], "%lu", &etats) == 1) continue;
    if (strcmp(argv[i], "--reglages") == 0) { reglages = argv[i + 1]; continue; }
    if (strcmp(argv[i], "--journal") == 0) { journal = argv[i + 1]; continue; }
    fprintf(stderr, "option invalide : %s\n", argv[i]);
    return 2;
  }
  if (i != argc) {
    fprintf(stderr, "option sans valeur : %s\n", argv[i]);
    return 2;
  }

  /* 1. Version, horloge (ici : la même que celle des instants simulés, partie de 1 s). */
  s = vqtx_check_abi(VQ_ABI_MAJOR, VQ_ABI_MINOR);
  if (s != VQ_OK) {
    erreur("vqtx_check_abi", s);
    return 2;
  }
  t = 1000000000u;
  /* VQ_NO_EVENT : horloge déjà employée ou ancrée, les instants ne sont pas dans celle de l'hôte
     (le bilan le dit, champ clock_anchor). */
  if (vqtx_set_clock_anchor(t) != VQ_OK) fprintf(stderr, "ancre d'horloge non posée\n");

  /* 2. Préparation du fichier (empreintes, manifeste). */
  s = vqtx_create(&tx);
  if (s != VQ_OK) {
    erreur("vqtx_create", s);
    return 2;
  }
  s = vqtx_prepare_file(tx, fichier, strlen(fichier), &prep);
  if (s != VQ_OK) {
    erreur("vqtx_prepare_file", s);
    vqtx_destroy(tx);
    return 2;
  }
  printf("PREPARE taille=%llu morceaux=%u\n", (unsigned long long)prep.file_size, (unsigned)prep.chunk_count);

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

  taille = (size_t)info.frame_width * info.frame_height;
  attente = (uint8_t *)calloc(taille, 1);
  affiche = (uint8_t *)calloc(taille, 1);
  out = fopen(images, "wb");
  if (attente == NULL || affiche == NULL || out == NULL) {
    fprintf(stderr, "mémoire ou fichier %s\n", images);
    vqtx_halt(tx);
    vqtx_destroy(tx);
    return 2;
  }
  fwrite("VQFRAMES", 1, 8, out);
  ecrire_u32(out, info.frame_width);
  ecrire_u32(out, info.frame_height);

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
  code = montres == etats ? 0 : 1;
  free(attente);
  free(affiche);
  s = vqtx_destroy(tx);
  if (s != VQ_OK) erreur("vqtx_destroy", s);
  return code;
}
