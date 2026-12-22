/*
 * classer_rx.c : rejoue des cas de la règle du contenu livré (ADR 0019) par
 * vqrx_classify_delivered (ABI 3.1), compilé en C et en C++ par crates/capi/rx/tests/contenu_livre_c.rs.
 * Ce n'est pas un exemple d'usage.
 *
 *   classer_rx CAS SORTIE
 *
 * CAS : suite de cas, chacun : longueur du nom (uint32 petit-boutiste), nom (UTF-8), longueur du
 * contenu (uint32 petit-boutiste), contenu. SORTIE : une ligne par cas, la réponse JSON (appel en
 * deux temps), ou « ERREUR code » si la fonction rend une erreur. Code de retour : 0 si tous les
 * cas ont été lus et rejoués, 2 sinon.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "vorqalux.h"

static int lire_u32(FILE *f, uint32_t *v) {
  unsigned char b[4];
  if (fread(b, 1, 4, f) != 4) return 0;
  *v = (uint32_t)b[0] | ((uint32_t)b[1] << 8) | ((uint32_t)b[2] << 16) | ((uint32_t)b[3] << 24);
  return 1;
}

/* Lit n octets dans un tampon alloué (au moins un octet, pour ne jamais passer NULL avec n = 0
   à fread) ; NULL en cas d'échec. */
static unsigned char *lire(FILE *f, uint32_t n) {
  unsigned char *b = (unsigned char *)malloc(n > 0 ? n : 1);
  if (b == NULL) return NULL;
  if (n > 0 && fread(b, 1, n, f) != n) {
    free(b);
    return NULL;
  }
  return b;
}

int main(int argc, char **argv) {
  FILE *cas, *sortie;
  uint32_t ln, lc;
  unsigned long nombre = 0;
  if (argc < 3) return 2;
  cas = fopen(argv[1], "rb");
  sortie = fopen(argv[2], "wb");
  if (cas == NULL || sortie == NULL) return 2;
  while (lire_u32(cas, &ln)) {
    unsigned char *nom, *contenu;
    char *json;
    size_t n = 0;
    vq_status s;
    nom = lire(cas, ln);
    if (nom == NULL || !lire_u32(cas, &lc)) return 2;
    contenu = lire(cas, lc);
    if (contenu == NULL) return 2;
    s = vqrx_classify_delivered((const char *)nom, ln, contenu, lc, NULL, 0, &n);
    if (s != VQ_E_BUFFER_TOO_SMALL) {
      fprintf(sortie, "ERREUR %d\n", (int)s);
    } else {
      json = (char *)malloc(n);
      if (json == NULL) return 2;
      s = vqrx_classify_delivered((const char *)nom, ln, contenu, lc, json, n, &n);
      if (s == VQ_OK && strlen(json) + 1 == n) {
        fprintf(sortie, "%s\n", json);
      } else {
        fprintf(sortie, "ERREUR %d\n", (int)s);
      }
      free(json);
    }
    free(nom);
    free(contenu);
    nombre++;
  }
  fclose(cas);
  fclose(sortie);
  printf("CAS %lu\n", nombre);
  return 0;
}
