# c06 : codes LT et distribution de soliton

## Sources lues

- https://en.wikipedia.org/wiki/Luby_transform_code, révision 1374459086 du 2026-09-12 (source
  secondaire), lue le 2026-12-06.
- https://en.wikipedia.org/wiki/Soliton_distribution, révision 1379972852 du 2026-10-13 (source
  secondaire), lue le 2026-12-06.

## Ce qu'elles disent

- Encodage : XOR de blocs du message ; « There is only one parameter that can be used to optimize a
  straight LT code: the degree distribution. » ; indices tirés uniformément.
- Décodage : les paquets de degré 1 sont résolus d'abord, puis retirés des autres (effeuillage) ;
  « This decoding procedure works because A ⊕ A = 0 for any bit string A. »
- Origine : « invented by Michael Luby in 1998 and published in 2002 » ; référence : M. Luby,
  « LT Codes », 43rd Annual IEEE Symposium on Foundations of Computer Science, 2002.
- Distribution idéale : p(1) = 1/K, p(i) = 1/(i(i − 1)) pour i = 2..K. Distribution robuste : ajout de
  t(i) puis normalisation ; δ « interpreted as a failure probability », R = c·ln(K/δ)·√K,
  t(i) = R/(iK) pour i = 1..K/R − 1, t(K/R) = R·ln(R/δ)/K, t(i) = 0 au-delà ; « an additional spike at
  the value K/R ».
- L'article sur les codes LT ne donne **aucun** chiffre de surcoût ni de complexité ; l'article sur la
  distribution ne donne pas le nombre de symboles nécessaires.

## NON VÉRIFIÉ

- Article fondateur (FOCS 2002) : **non lu** (déjà noté par `docs/reports/data/pi_codes/n15_lt_codes.md`).
- Forme asymptotique du nombre de symboles nécessaires, K + O(√K·ln²(K/δ)) : relevée seulement dans un
  résumé de moteur de recherche citant arXiv 1504.01802 (page non ouverte) ; **NON VÉRIFIÉE**.
- Lecture de la normalisation Z comme rapport « symboles nécessaires / K » (présentée ainsi dans le
  livre de D. J. C. MacKay, chapitre sur les codes fontaines numériques, et dans son article « Fountain
  codes », IEE Proceedings - Communications 152(6), 2005, DOI 10.1049/ip-com:20050237) : livre et
  article **non lus** (page du livre introuvable à l'adresse essayée, HTTP 404) ; **NON VÉRIFIÉE**.
  Le calcul de Z (`calcul_familles.txt` § 4) est un CALCUL exact de la distribution ; son
  interprétation en surcoût est une HYPOTHÈSE.
- Arrondi de K/R à l'entier le plus proche dans le calcul : choix de ce calcul, la page ne dit pas
  comment traiter un K/R non entier.
