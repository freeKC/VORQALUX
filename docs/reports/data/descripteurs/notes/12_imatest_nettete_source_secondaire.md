# Note de lecture : netteté et réponse en fréquence spatiale (source secondaire)

- Titre : « Sharpness: What is it and how is it measured? » (documentation d'un éditeur de
  logiciel de mesure d'image).
- Adresse : https://www.imatest.com/docs/sharpness/
- Date de lecture : 2026-12-07 (lecture partielle ; citations courtes relues sur la page le
  2026-12-07).
- Nature : **source secondaire** (éditeur commercial) ; ne remplace pas ISO 12233 (note 11).

## Points lus

- « MTF is the contrast at a given spatial frequency » ; réponse en fréquence spatiale (SFR)
  donnée comme synonyme de MTF.
- MTF50 : fréquence où le contraste tombe à la moitié de sa valeur aux basses fréquences ; elle
  « increases with increasing software sharpening » ; MTF50P (rapportée au pic) y est « much less
  sensitive to software sharpening ».
- Bord incliné : « The edge is slanted so MTF is calculated from the average of many sampling
  phases » ; angles de 3 à 7 degrés ; la page attribue à ISO 12233 la recommandation de 5 ou
  5,71 degrés (arctan 0,1), non vérifiée (note 11).
- La méthode « may give optimistic results in systems with strong image-dependent sharpening ».
- MTF10 et MTF20 (tableau des indicateurs de synthèse) : « Spatial frequencies where MTF is 10 or
  20% of the zero frequency or peak MTF » ; « Noise can strongly affect results at the 10% levels
  or lower ».

## Ce que l'équipe en retient

1. Un rapport de contraste mesuré sur des barres n'est pas une MTF : c'est une réponse en
   contraste à des créneaux, que le labo appelle déjà « rapport de contraste »
   (`lab/docs/METRIQUES.md` § 6). Le rapport le nomme ainsi et ne l'appelle jamais MTF.
2. L'accentuation du téléphone gonfle la netteté apparente : la mesure se fait accentuation
   coupée quand la caméra l'annonce, et l'état effectif est publié (rapport § 5.3).
3. Le seuil de 10 % est sensible au bruit : le w10 du rapport (§ 5.3) se publie avec la
   dispersion de RC sur les images et le bruit de la prise (R-4).
4. Un bord incliné pourrait compléter la mire du labo plus tard ; aucun motif de ce type n'existe
   dans le dépôt (recherche dans `lab/crates/vq-lab-core/src/calib.rs`, quatre étalonnages
   seulement, l. 5-13).
