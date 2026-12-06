# c13 : codes LDPC à couplage spatial et décodage par fenêtre glissante

## Source lue

- https://arxiv.org/abs/1106.0075, « Windowed Decoding of Spatially Coupled Codes », page de résumé
  lue le 2026-12-06 (article non lu). La page indique « Accepted for publication in the IEEE
  Transactions on Information Theory, November 2012 ». Recherche faite le même jour par termes
  techniques seulement (décodage par fenêtre, codes LDPC à couplage spatial, canal à effacement),
  sans nom de personne.

## Ce que dit le résumé

- Motivation : pour de bonnes performances, « one needs large blocklengths. This in turn implies a
  large latency and decoding complexity. »
- Principe : un décodeur par fenêtre « that aims to retain many of the attractive features of belief
  propagation » ; le code est une chaîne de sections couplées, et le décodeur ne travaille que sur une
  fenêtre de sections voisines (précision tirée d'un extrait de la version HTML de l'article affiché
  par la recherche, non relue dans l'article : NON VÉRIFIÉE).
- Canal étudié : « For the memoryless binary erasure channel ».
- Résultat annoncé : « the performance approaches that of belief propagation exponentially fast in the
  window size ».

## Lecture pour le projet

- Code à rendement fixe, défini par une chaîne de sections : comme les LDPC de RFC 5170 (note c04),
  l'espace des symboles de réparation est fixé par la construction (R-3 du rapport) ; pas une fontaine.
- Visée : réduire latence et complexité pour un flux continu. Un fichier diffusé en carrousel n'a pas
  de budget de latence ; un récepteur arrivé en retard doit attendre le retour des sections passées
  (même remarque que pour RFC 8681, note c05 ; HYPOTHÈSE, non étudiée).
- Statut dans l'étude : **non évalués**, raison écrite au rapport (§ 3.10) ; rien n'empêche de les
  reprendre si la phase E2 montre un manque qu'ils pourraient combler.

## NON VÉRIFIÉ

- Surcoût de réception à longueur finie, complexité chiffrée, mémoire : article non lu.
- Bibliothèque publique pour effacements : aucune recherchée.
- Brevets : non traités ici ; `docs/reports/PI_codes_de_reconstruction.md` ne nomme pas cette famille
  (recherche textuelle du 2026-12-06).
