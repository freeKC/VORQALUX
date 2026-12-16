/*
 * tout_tx.c : appelle CHAQUE fonction vqtx_ de vorqalux.h au moins une fois et contrôle le code
 * rendu (essai d'édition de liens et d'appel, relecture MIG-10, C1). Compilé en C et en C++ par
 * crates/capi/tx/src/entete.rs. Ce n'est pas un exemple d'usage : voir examples/vqtx_emettre.c.
 *
 *   tout_tx   -> code 0 et « TOUT OK » si tout est conforme
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "vorqalux.h"

static int echecs = 0;

static void attendu(const char *quoi, vq_status recu, vq_status voulu) {
  if (recu != voulu) {
    printf("ECHEC %s : %d au lieu de %d\n", quoi, (int)recu, (int)voulu);
    echecs++;
  }
}

int main(void) {
  static const char reglages[] =
      "{\"program\":null,\"code\":1,\"cell\":2,\"module\":8,\"render_threads\":1,\"initial_counter\":5}";
  static const char nom[] = "tout.bin";
  static const char absent[] = "fichier-absent-de-tout-tx.bin";
  static const char motif[] = "essai";
  vqtx_sender tx = 0, autre = 0;
  vqtx_prepared prep = VQTX_PREPARED_INIT;
  vqtx_surface zone = VQTX_SURFACE_INIT;
  vqtx_start_info info = VQTX_START_INFO_INIT;
  uint8_t *donnees, *pixels;
  uint64_t fait = 0, total = 0;
  uint32_t issue = 99, pret = 9, action = 99;
  size_t n = 0, taille;
  char tampon[4096];
  char *bilan;

  if (vqtx_abi_version() != (((uint32_t)VQ_ABI_MAJOR << 16) | VQ_ABI_MINOR)) { printf("ECHEC version\n"); echecs++; }
  attendu("check_abi", vqtx_check_abi(VQ_ABI_MAJOR, VQ_ABI_MINOR), VQ_OK);
  attendu("check_abi futur", vqtx_check_abi(VQ_ABI_MAJOR, VQ_ABI_MINOR + 1), VQ_E_ABI_MISMATCH);
  attendu("last_error", vqtx_last_error_message(tampon, sizeof tampon, &n), VQ_OK);
  attendu("engine_info", vqtx_engine_info_json(tampon, sizeof tampon, &n), VQ_OK);
  {
    vq_status s = vqtx_set_clock_anchor(1000000000u);
    if (s != VQ_OK && s != VQ_NO_EVENT) { printf("ECHEC set_clock_anchor %d\n", (int)s); echecs++; }
  }

  attendu("create", vqtx_create(&tx), VQ_OK);
  attendu("create autre", vqtx_create(&autre), VQ_OK);
  attendu("prepare_file absent", vqtx_prepare_file(autre, absent, strlen(absent), &prep), VQ_E_IO);
  donnees = (uint8_t *)calloc(20000, 1);
  if (donnees == NULL) return 2;
  attendu("prepare_bytes", vqtx_prepare_bytes(tx, nom, strlen(nom), donnees, 20000, &prep), VQ_OK);
  free(donnees);
  attendu("prepare_progress", vqtx_prepare_progress(tx, &fait, &total), VQ_OK);
  if (fait != total || total != 20000) { printf("ECHEC progression %llu/%llu\n", (unsigned long long)fait, (unsigned long long)total); echecs++; }
  attendu("cancel", vqtx_cancel(autre), VQ_OK);

  zone.width = 1280;
  zone.height = 800;
  zone.refresh_hz = 120.0;
  attendu("preview_json", vqtx_preview_json(reglages, strlen(reglages), &zone, tampon, sizeof tampon, &n), VQ_OK);
  attendu("start", vqtx_start(tx, reglages, strlen(reglages), &zone, NULL, 0, &info), VQ_OK);
  attendu("start_json", vqtx_start_json(tx, NULL, 0, &n), VQ_E_BUFFER_TOO_SMALL);
  taille = (size_t)info.frame_width * info.frame_height;
  pixels = (uint8_t *)malloc(taille); /* non initialisé : permis par l'en-tête */
  if (pixels == NULL) return 2;
  attendu("stage", vqtx_stage(tx, pixels, taille, VQ_PIXEL_Y8, 60000, &issue), VQ_OK);
  if (issue != VQTX_STAGE_STAGED) { printf("ECHEC issue %u\n", (unsigned)issue); echecs++; }
  attendu("commit", vqtx_commit(tx, &pret), VQ_OK);
  if (pret != 1) { printf("ECHEC commit %u\n", (unsigned)pret); echecs++; }
  attendu("on_vsync", vqtx_on_vsync(tx, 1000000000u, &action), VQ_OK);
  if (action != VQTX_VSYNC_SHOW) { printf("ECHEC action %u\n", (unsigned)action); echecs++; }
  attendu("halt", vqtx_halt(tx), VQ_OK);
  attendu("stage après halt", vqtx_stage(tx, pixels, taille, VQ_PIXEL_Y8, 0, &issue), VQ_OK);
  if (issue != VQTX_STAGE_STOPPED) { printf("ECHEC issue après arrêt %u\n", (unsigned)issue); echecs++; }
  free(pixels);
  attendu("finish_json", vqtx_finish_json(tx, motif, strlen(motif), NULL, 0, &n), VQ_E_BUFFER_TOO_SMALL);
  bilan = (char *)malloc(n);
  if (bilan == NULL) return 2;
  attendu("finish_json", vqtx_finish_json(tx, motif, strlen(motif), bilan, n, &n), VQ_OK);
  if (strstr(bilan, "\"states_shown\":1") == NULL) { printf("ECHEC bilan\n"); echecs++; }
  free(bilan);
  attendu("destroy", vqtx_destroy(tx), VQ_OK);
  attendu("destroy autre", vqtx_destroy(autre), VQ_OK);
  attendu("destroy bis", vqtx_destroy(tx), VQ_E_INVALID_HANDLE);

  if (echecs == 0) printf("TOUT OK\n");
  return echecs == 0 ? 0 : 1;
}
