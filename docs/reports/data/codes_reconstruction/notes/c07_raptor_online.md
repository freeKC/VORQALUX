# c07 : codes Raptor et codes en ligne (sources secondaires)

## Sources lues

- https://en.wikipedia.org/wiki/Raptor_code, lue le 2026-12-06 (révision non relevée ; la page porte
  des bandeaux de maintenance « citations »).
- https://en.wikipedia.org/wiki/Online_codes, lue le 2026-12-06 (révision non relevée).

## Codes Raptor

- Structure : « formed by the concatenation of two codes » ; précode « A fixed rate erasure code,
  usually with a fairly high rate » ; code intérieur « a form of LT codes ».
- « the first known class of fountain codes with linear time encoding and decoding » (affirmation de
  la page, article fondateur non lu).
- RaptorQ : échec « less than 1% » à k symboles, « less than one in a million » à k + 2 (reprise de
  RFC 6330 § 5.8, note c01, qui fait foi).
- Systématique ou non : « may be systematic or non-systematic ».
- Référence : A. Shokrollahi, « Raptor Codes », IEEE Transactions on Information Theory, vol. 52,
  juin 2006, p. 2551-2567 (**non lu**).

## Codes en ligne

- Code extérieur : « the outer encoding is an erasure code which produces auxiliary blocks that are
  appended to the message blocks » ; code intérieur : « generates a stream of check blocks ».
- Paramètres suggérés : « q=3 and ε=0.01 » ; « A message of n blocks can be recovered, with high
  probability, from (1+3ε)n check blocks. »
- Non systématiques (page Raptor : « Online codes are an example of a non-systematic fountain code »).
- Référence : rapport technique de P. Maymounkov, NYU TR2002-833 (lien de la page, **non lu**).
- Implémentation citée : une bibliothèque Ruby archivée (non consultée).

## NON VÉRIFIÉ

- Complexité linéaire des codes Raptor et des codes en ligne : affirmée par des pages secondaires,
  articles fondateurs non lus.
- Surcoût (1 + 3ε) des codes en ligne : page secondaire seulement.
