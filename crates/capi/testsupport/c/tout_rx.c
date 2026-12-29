/*
 * tout_rx.c : appelle CHAQUE fonction vqrx_ de vorqalux.h au moins une fois et contrôle le code
 * rendu (essai d'édition de liens et d'appel, relecture MIG-10, C1). Compilé en C et en C++ par
 * crates/capi/rx/src/entete.rs. Ce n'est pas un exemple d'usage : voir examples/vqrx_recevoir.c.
 *
 *   tout_rx MAGASIN   (dossier neuf)    -> code 0 et « TOUT OK » si tout est conforme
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

/* Sortie texte en deux temps : taille, puis lecture ; un instantané peut grandir entre les deux
   appels (fils de réception actifs) : recommencer avec la nouvelle taille, comme le dit l'en-tête. */
static void texte(const char *quoi, vq_status (*f)(vqrx_receiver, char *, size_t, size_t *), vqrx_receiver h) {
  size_t n = 0;
  char *b = NULL;
  vq_status s;
  int essais = 0;
  attendu(quoi, f(h, NULL, 0, &n), VQ_E_BUFFER_TOO_SMALL);
  do {
    free(b);
    b = (char *)malloc(n);
    if (b == NULL) { echecs++; return; }
    s = f(h, b, n, &n);
  } while (s == VQ_E_BUFFER_TOO_SMALL && ++essais < 10);
  attendu(quoi, s, VQ_OK);
  if (s == VQ_OK && strlen(b) + 1 != n) { printf("ECHEC %s : longueur\n", quoi); echecs++; }
  free(b);
}

int main(int argc, char **argv) {
  const char *magasin;
  vqrx_config cfg = VQRX_CONFIG_INIT;
  vqrx_receiver rx = 0;
  vqrx_frame fr = VQRX_FRAME_INIT;
  vqrx_observation obs = VQRX_OBSERVATION_INIT;
  vqrx_offer offre = VQRX_OFFER_INIT;
  vqrx_progress_info p = VQRX_PROGRESS_INFO_INIT;
  vqrx_result r = VQRX_RESULT_INIT;
  uint8_t id[32];
  uint8_t plan[64 * 48];
  uint8_t entrelace[2 * 64 * 48];
  size_t n = 0;
  char tampon[4096];
  if (argc < 2) return 2;
  magasin = argv[1];
  memset(id, 7, sizeof id);
  memset(plan, 128, sizeof plan);
  memset(entrelace, 128, sizeof entrelace);

  if (vqrx_abi_version() != (((uint32_t)VQ_ABI_MAJOR << 16) | VQ_ABI_MINOR)) { printf("ECHEC version\n"); echecs++; }
  attendu("check_abi", vqrx_check_abi(VQ_ABI_MAJOR, VQ_ABI_MINOR), VQ_OK);
  attendu("check_abi futur", vqrx_check_abi(VQ_ABI_MAJOR + 1, 0), VQ_E_ABI_MISMATCH);
  attendu("last_error", vqrx_last_error_message(tampon, sizeof tampon, &n), VQ_OK);
  if (strstr(tampon, "ABI_MISMATCH") == NULL) { printf("ECHEC message : %s\n", tampon); echecs++; }
  {
    size_t m = 0;
    attendu("engine_info", vqrx_engine_info_json(NULL, 0, &m), VQ_E_BUFFER_TOO_SMALL);
    attendu("engine_info", vqrx_engine_info_json(tampon, sizeof tampon, &m), VQ_OK);
  }

  cfg.storage_root = magasin;
  cfg.storage_root_len = strlen(magasin);
  cfg.disk_budget = (uint64_t)1 << 24;
  attendu("open", vqrx_open(&cfg, &rx), VQ_OK);
  fr.width = 64;
  fr.height = 48;
  fr.row_stride = 64;
  fr.data = plan;
  fr.len = sizeof plan;
  attendu("submit_frame", vqrx_submit_frame(rx, &fr), VQ_OK);
  /* 3.1 : même image en YUYV (Y0 U Y1 V), puis largeur impaire et pas de ligne trop court. */
  fr.pixel_format = VQ_PIXEL_YUYV;
  fr.row_stride = 2 * 64;
  fr.data = entrelace;
  fr.len = sizeof entrelace;
  attendu("submit_frame yuyv", vqrx_submit_frame(rx, &fr), VQ_OK);
  fr.width = 63;
  attendu("submit_frame yuyv impaire", vqrx_submit_frame(rx, &fr), VQ_E_INVALID_ARGUMENT);
  fr.width = 64;
  fr.row_stride = 64;
  attendu("submit_frame yuyv pas", vqrx_submit_frame(rx, &fr), VQ_E_INVALID_ARGUMENT);
  {
    /* 3.4 : seconde source, état de l'appareil, trace dans le dossier du magasin. */
    vqrx_source_config source = VQRX_SOURCE_CONFIG_INIT;
    uint32_t issue = 9;
    static const char appareil[] = "{\"thermal_status\":1}";
    char trace[2048];
    fr.pixel_format = VQ_PIXEL_Y8;
    fr.data = plan;
    fr.len = sizeof plan;
    source.front_threads = 1;
    source.ldpc_threads = 1;
    source.standby = VQRX_STANDBY_EXEMPT;
    obs.present = VQRX_OBSERVATION_HAS_EXPOSURE | VQRX_OBSERVATION_HAS_ISO;
    obs.exposure_ns = 2000000;
    obs.iso = 400;
    if (strlen(magasin) + 16 > sizeof trace) return 2;
    strcpy(trace, magasin);
    strcat(trace, "/trace.jsonl");
    attendu("start_trace", vqrx_start_trace(rx, trace, strlen(trace), 0), VQ_OK);
    attendu("submit_source_frame inconnue", vqrx_submit_source_frame(rx, 1, &fr, &obs), VQ_E_INVALID_STATE);
    attendu("declare_source", vqrx_declare_source(rx, 1, &source), VQ_OK);
    attendu("declare_source borne", vqrx_declare_source(rx, VQRX_MAX_SOURCES, NULL), VQ_E_INVALID_ARGUMENT);
    attendu("submit_source_frame", vqrx_submit_source_frame(rx, 1, &fr, &obs), VQ_OK);
    attendu("submit_source_frame sans observation", vqrx_submit_source_frame(rx, 0, &fr, NULL), VQ_OK);
    attendu("set_device_state", vqrx_set_device_state(rx, appareil, strlen(appareil)), VQ_OK);
    attendu("stop_source", vqrx_stop_source(rx, 1), VQ_OK);
    attendu("stop_trace", vqrx_stop_trace(rx, &issue), VQ_OK);
    if (issue != VQRX_TRACE_CLOSED) { printf("ECHEC issue %u\n", (unsigned)issue); echecs++; }
  }
  attendu("pending_offer", vqrx_pending_offer(rx, &offre), VQ_NO_EVENT);
  attendu("confirm", vqrx_confirm(rx, id), VQ_E_UNKNOWN_SESSION);
  attendu("progress", vqrx_progress(rx, &p), VQ_OK);
  texte("snapshot_json", vqrx_snapshot_json, rx);
  attendu("pause", vqrx_pause(rx), VQ_OK);
  attendu("resume", vqrx_resume(rx), VQ_OK);
  attendu("finalize", vqrx_finalize(rx, &r), VQ_OK);
  if (r.status != VQRX_RESULT_NOTHING_RECEIVED) { printf("ECHEC statut %u\n", (unsigned)r.status); echecs++; }
  texte("result_json", vqrx_result_json, rx);
  attendu("final_path", vqrx_final_path(rx, NULL, 0, &n), VQ_E_NOT_COMPLETE);
  attendu("destroy", vqrx_destroy(rx), VQ_OK);
  attendu("destroy bis", vqrx_destroy(rx), VQ_E_INVALID_HANDLE);
  {
    size_t m = 0;
    attendu("sessions_json", vqrx_sessions_json(magasin, strlen(magasin), NULL, 0, &m), VQ_E_BUFFER_TOO_SMALL);
    attendu("sessions_json", vqrx_sessions_json(magasin, strlen(magasin), tampon, sizeof tampon, &m), VQ_OK);
  }
  attendu("delete_session", vqrx_delete_session(magasin, strlen(magasin), id), VQ_E_UNKNOWN_SESSION);
  {
    /* 3.1 : sens d'un fichier livré, sans poignée (appel en deux temps). */
    static const char nom[] = "partage.txt";
    static const char lien[] = "https://example.com/";
    size_t m = 0;
    attendu("classify_delivered", vqrx_classify_delivered(nom, strlen(nom), (const uint8_t *)lien, strlen(lien), NULL, 0, &m), VQ_E_BUFFER_TOO_SMALL);
    attendu("classify_delivered", vqrx_classify_delivered(nom, strlen(nom), (const uint8_t *)lien, strlen(lien), tampon, sizeof tampon, &m), VQ_OK);
    if (strstr(tampon, "\"kind\":\"link\"") == NULL || strlen(tampon) + 1 != m) { printf("ECHEC classify : %s\n", tampon); echecs++; }
    attendu("classify_delivered nul", vqrx_classify_delivered(NULL, 3, NULL, 0, tampon, sizeof tampon, &m), VQ_E_INVALID_ARGUMENT);
  }

  if (echecs == 0) printf("TOUT OK\n");
  return echecs == 0 ? 0 : 1;
}
