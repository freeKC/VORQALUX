# c08 : codage linéaire aléatoire creux (RLNC creux)

## Source lue

- https://arxiv.org/abs/1607.05037, « A Markov Chain Model for the Decoding Probability of Sparse
  Network Coding », P. Garrido, D. E. Lucani, R. Agüero, déposé le 2016-07-18, révisé le 2016-07-22
  (v3). Page de résumé lue le 2026-12-06 ; article non lu.

## Ce que dit le résumé

- RLNC « suffers from a high computational complexity », ce qui motive les variantes creuses.
- Le codage creux à densité réglable combine « only few packets » par transmission ; « The amount of
  data packets to be combined in each transmissions can be set from a density parameter/distribution. »
- Le modèle suit « the decoding matrix rank, and the number of non-zero columns at such matrix ».

## Références relevées par un moteur de recherche (non lues)

- S. Feizi, D. Lucani, M. Médard, « Tunable sparse network coding », International Zurich Seminar on
  Communications, 2012.
- S. Feizi, D. E. Lucani, C. W. Sørensen, A. Makhdoumi, M. Médard, « Tunable sparse network coding for
  multicast networks », NetCod 2014 ; selon le résumé relevé, la densité croît au fil de la
  transmission, avec un compromis entre temps de complétion et complexité de décodage.
- Selon des résumés relevés (non vérifiés) : la parcimonie réduit la complexité « but degrades the
  decoding probability especially at the end of the transmission ».

## NON VÉRIFIÉ

- Tout chiffre de surcoût d'un RLNC creux : aucune formule fermée lue ; seule la probabilité de rang
  plein d'un code **dense** à coefficients uniformes se calcule directement (rapport § 6.3,
  `calcul_familles.txt` § 3).
- Licence et conditions de la bibliothèque RLNC la plus citée : voir la note c11.
- Situation des brevets : `docs/reports/PI_codes_de_reconstruction.md` § 5.3 (non refaite).
