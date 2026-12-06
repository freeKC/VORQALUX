# c09 : codes à réparation locale (LRC)

## Sources lues

- https://www.usenix.org/conference/atc12/technical-sessions/presentation/huang, page de l'article
  « Erasure Coding in Windows Azure Storage », C. Huang et sept co-auteurs, USENIX ATC 2012, p. 15-26 ;
  résumé lu le 2026-12-06 (article non lu).
- https://en.wikipedia.org/wiki/Locally_recoverable_code, révision du 2026-11-16 (source secondaire),
  lue le 2026-12-06.

## Ce qu'elles disent

- Résumé USENIX : le code « reduces the number of erasure coding fragments that need to be read when
  reconstructing data fragments that are offline » ; « reduces the bandwidth and I/Os required for
  repair reads over prior codes » ; « while still keeping the storage overhead low ».
- Encyclopédie : localité d'une coordonnée (« The number ri is said to be the locality of the i-th
  coordinate of the code ») ; borne d ≤ n − k − ⌈k/r⌉ + 2 pour des ensembles de localité disjoints de
  taille r + 1 (attribuée à Cadambe et Mazumdar, 2013) ; construction de Tamo et Barg (ISIT 2014) ;
  introduction attribuée à Papailiopoulos et Dimakis (ISIT 2012, arXiv 1206.3804) ; domaine
  « distributed and cloud storage systems ».

## Lecture pour le projet

- Domaine d'origine : réparer un fragment perdu d'un système de stockage en lisant peu d'autres
  fragments. Transposition à la diffusion optique : un groupe local de r chunks plus une parité
  locale, et des parités globales ; le gain recherché est le nombre de lectures disque par symbole
  réparé, grandeur que le dépôt cite déjà (`RECHERCHE_V3.md` § 6 : « Le nombre de lectures pour un XOR
  de degré d est jusqu'à d, pas gratuit »).
- Applicabilité à un canal sans retour et à des récepteurs qui arrivent en retard : NON VÉRIFIÉE
  (aucune source lue ne traite ce cas).
- Brevets : `docs/reports/PI_codes_de_reconstruction.md` § 5.4 (non refait).
