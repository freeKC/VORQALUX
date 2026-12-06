# c10 : codes produits

## Sources

- https://arxiv.org/abs/1206.2276, « Irregular Product Codes », M. Alipour, O. Etesami, G. Maatouk,
  A. Shokrollahi, déposé le 2012-06-11 ; page de résumé lue le 2026-12-06 (article non lu). Le résumé
  dit étudier ces codes « over erasure channels » et cite « more interaction between row and column
  codes during decoding » comme un avantage des codes produits irréguliers « As opposed to (standard)
  product codes ».
- Référence fondatrice relevée par un moteur de recherche le 2026-12-06 (**non lue**) : P. Elias,
  « Error-free coding », IRE Transactions on Information Theory, PGIT-4, p. 29-37, septembre 1954.
  Selon les résumés relevés (non vérifiés sur l'article) : longueur, dimension et distance minimale
  du produit sont les produits de celles des codes composants ; décodage itératif par lignes et
  colonnes.
- https://en.wikipedia.org/wiki/Product_code : page d'homonymie sans rapport (lue le 2026-12-06).

## Ce que le dépôt dit déjà (lecture du dépôt, pas de la littérature)

- `RECHERCHE_V3.md` § 4.1 : code produit systématique RS par axe sur GF(256), `n_i <=255`, rendement
  produit des k_i/n_i ; oracle XOR à une parité par axe ; « Le solveur ne prétend pas résoudre toute
  configuration d'effacements (ex. rectangle 2×2 perdu en 2D) ».
- `docs/reports/M4_etude_fragments.md` § 3 et § 4 : option « d2 produit 8×8 » au niveau des fragments
  d'un paquet P0 (SIMULATION) ; rendement 0,790 (CALCUL du dépôt), temps total allongé.

## NON VÉRIFIÉ

- Propriétés de distance et de décodage itératif sur effacements : non lues dans une source primaire.
- Bibliothèque publique de codes produits pour effacements : aucune identifiée.
- Brevets : `docs/reports/PI_codes_de_reconstruction.md` § 5.5 (non refait).
