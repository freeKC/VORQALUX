# Séance du 2026-12-23 : petits contenus, téléphone vers webcam d'un PC

Date : 2026-12-23. Nature de la preuve : **matériel réel** (écran du téléphone filmé par la webcam intégrée
d'un portable). C'est le lot 3 de l'[ADR 0022](../../docs/adr/0022-petits-contenus-bourrage-connu.md), dont
les seuils étaient écrits avant la séance.

**En bref**
- **Texte de 55 octets** : 0,020 à 0,051 s après l'accord avec le nouveau récepteur (cinq prises), contre
  46,5 et 52,9 s avec l'ancien (deux témoins).
- **10 Kio** : 1,4 à 2,4 s (trois prises), contre 61,7 s avec l'ancien (un témoin).
- **100 Kio** : 22,8 à 44,9 s (cinq prises). Le seuil de 20 s n'est **pas tenu** et les prises ne sont **pas
  concluantes** : le montage n'était pas celui de l'ADR.
- Les seize fichiers sont identiques à la source (SHA-256).
- **Erreur de montage du pilote** : la webcam n'avait pas les réglages recommandés. Le canal était moins bon que
  celui du 2026-12-22, et la condition de canal du critère n'est remplie que par une prise de texte.
- **Les prises sont à refaire** avec les réglages recommandés. Le propriétaire les a remises à plus tard, sans
  date. Le lot 3 reste **ouvert**.
- **Le soir même**, un complément au bon montage et sur le téléphone : voir la fin de ce rapport. Le relevé ci-dessous
  est celui de l'après-midi, inchangé.

## Montage

| Élément | Valeur |
|---|---|
| Émetteur | Galaxy S24+ tenu à la main, plein écran, programme par défaut, paquet de débogage de la révision `885416a` (émetteur non modifié) |
| Webcam | intégrée au portable, NV12 1280 × 720 à 30 i/s, pose automatique, gain 64 sur 128 (lu dans les seize bilans) |
| Application Windows | lancée par sa sous-commande cachée `receive` : premier fichier accepté automatiquement |
| Ancien récepteur | exécutable d'essai `885416a`, SHA-256 `063e6a9ddb837ee275b00f35d99ebf204a8ad16e8fd83255adca8128a53a352c` |
| Nouveau récepteur | exécutable d'essai `681052d`, SHA-256 `2493bcd3bb71d49e36be2e3e1506b4dbd220e78c4a6694cc11e0174916414c84` |
| Contenus | neufs à chaque prise, d'empreinte SHA-256 connue d'avance |
| Durée | `time.complete_ms` - `time.attach_ms`, donc de l'accord à la fin |

Les bilans ne nomment pas l'exécutable. Ils le confirment indirectement : `symbols_needed` vaut 1 024 pour les
trois témoins, et 1, 40 ou 400 pour les autres prises.

### Écarts avec le montage prévu

L'ADR demandait « le même montage que l'essai du 2026-12-22 ». Trois points diffèrent :

1. **Réglages de la webcam : erreur de montage du pilote.** La sous-commande `receive` a été lancée sans
   options. Elle prend alors les défauts des outils experts : 1280 × 720, pose et gain inchangés. L'écran « Recevoir » simple, employé le 22, demande 1920 × 1080, une pose courte et
   le gain maximal (lu dans `apps/desktop/src/recv.rs`). L'effet de cette différence n'a pas été mesuré.
2. **Accord.** Il était automatique. Le 22, il avait été donné à la main sur l'écran « Recevoir ».
3. **Témoin.** L'exécutable d'essai `885416a` a remplacé la version 0.3.1 publiée.

Les durées du 23 ne se comparent donc qu'entre elles, pas avec les 35,7 s du 22.

## Résultats

Dans l'ordre des prises, relevé dans les bilans. « Attache » est l'instant de l'accord depuis l'ouverture de la
réception : il comprend la visée et, pour les fichiers, leur choix à la main sur le téléphone.

| Prise | Récepteur | Attache (s) | Durée (s) | Symboles reçus | dont avant l'accord | Stockés | Nécessaires | Critère d'IND-I1-39 |
|---|---|---:|---:|---:|---:|---:|---:|---|
| témoin texte 1 | ancien | 23,7 | 46,500 | 1 056 | 5 | 1 026 | 1 024 | ne conclut pas |
| témoin texte 2 | ancien | 13,9 | 52,859 | 1 029 | 8 | 1 024 | 1 024 | ne conclut pas |
| texte 1 | nouveau | 14,1 | 0,051 | 20 | 5 | 5 | 1 | voie courte |
| texte 2 | nouveau | 13,3 | 0,020 | 23 | 8 | 8 | 1 | voie courte |
| texte 3 | nouveau | 12,8 | 0,036 | 2 | 2 | 2 | 1 | voie courte |
| texte 4 | nouveau | 13,0 | 0,025 | 10 | 5 | 10 | 1 | voie courte |
| texte 5 | nouveau | 13,0 | 0,035 | 5 | 5 | 5 | 1 | voie courte |
| 100 Kio 1 | nouveau | 40,7 | 42,828 | 407 | 5 | 402 | 400 | voie courte |
| 10 Kio 1 | nouveau | 27,9 | 1,969 | 45 | 5 | 40 | 40 | voie courte |
| 10 Kio 2 | nouveau | 29,2 | 2,448 | 45 | 5 | 40 | 40 | voie courte |
| 10 Kio 3 | nouveau | 25,6 | 1,437 | 45 | 5 | 40 | 40 | voie courte |
| 100 Kio 2 | nouveau | 24,8 | 22,797 | 406 | 5 | 401 | 400 | voie courte |
| 100 Kio 3 | nouveau | 47,7 | 44,857 | 406 | 2 | 401 | 400 | voie courte |
| 100 Kio 4 | nouveau | 23,7 | 43,501 | 402 | 5 | 402 | 400 | voie courte |
| 100 Kio 5 | nouveau | 27,1 | 42,525 | 404 | 5 | 404 | 400 | voie courte |
| témoin 10 Kio | ancien | 95,7 | 61,701 | 1 048 | 5 | 1 028 | 1 024 | ne conclut pas |

- « Reçus » : `bulk_symbols_received`, y compris ceux arrivés après la fin. « Stockés » : `symbols_unique` +
  `symbol_conflicts` ; aucun conflit dans les seize prises.
- `sessions_resumed` et `segment_records_recovered` valent 0 partout : aucune session reprise.
- **Par quel chemin le fichier a fini.** Les compteurs de la voie courte ne sont pas dans les bilans. Le critère
  d'IND-I1-39 (un seul morceau, aucune reprise, moins de 1 024 symboles stockés) conclut à la voie courte pour
  les treize prises du nouveau récepteur. Il ne conclut pas pour les trois témoins, ce qui est attendu.
- **Textes 1, 2, 3 et 5** : tous les symboles stockés étaient arrivés avant l'accord. Leur durée mesure donc le
  décodage et la vérification, pas la réception.
- La première prise de fichier devait être celle de 10 Kio ; le fichier de 100 Kio a été choisi par erreur. Elle
  est comptée comme « 100 Kio 1 ».
- 100 Kio 4 et 5 ont été ajoutées en tenant le téléphone immobile (relevé de séance) ; le témoin de 10 Kio a été
  ajouté aussi.

## Le canal pendant la séance

| Prise | Blocs c6:0 décodés / montrés | Part | Blocs décodés / états décodés | Rapport | États jamais vus | Symboles reçus par seconde | `new_symbols_per_s` |
|---|---:|---:|---:|---:|---:|---:|---:|
| témoin texte 1 | 423 / 666 | 63,5 % | 423 / 431 | 0,98 | 667 | 22,7 | 19,8 |
| témoin texte 2 | 412 / 670 | 61,5 % | 412 / 433 | 0,95 | 646 | 19,5 | 19,6 |
| texte 1 | 8 / 14 | 57,1 % | 8 / 22 | 0,36 | 0 | sans objet | 1,0 |
| texte 2 | 9 / 20 | 45,0 % | 9 / 29 | 0,31 | 1 | sans objet | 1,6 |
| texte 3 | 1 / 6 | 16,7 % | 1 / 8 | 0,13 | 0 | sans objet | 0,4 |
| texte 4 | 4 / 4 | 100,0 % | 4 / 8 | 0,50 | 0 | sans objet | 2,1 |
| texte 5 | 2 / 4 | 50,0 % | 2 / 6 | 0,33 | 0 | sans objet | 1,0 |
| 100 Kio 1 | 163 / 534 | 30,5 % | 163 / 349 | 0,47 | 584 | 9,5 | 14,4 |
| 10 Kio 1 | 18 / 30 | 60,0 % | 18 / 39 | 0,46 | 9 | 22,9 | 8,5 |
| 10 Kio 2 | 18 / 38 | 47,4 % | 18 / 44 | 0,41 | 14 | 18,4 | 8,3 |
| 10 Kio 3 | 18 / 26 | 69,2 % | 18 / 37 | 0,49 | 5 | 31,3 | 8,4 |
| 100 Kio 2 | 162 / 288 | 56,3 % | 162 / 198 | 0,82 | 269 | 17,8 | 13,2 |
| 100 Kio 3 | 164 / 552 | 29,7 % | 164 / 362 | 0,45 | 547 | 9,1 | 8,2 |
| 100 Kio 4 | 161 / 530 | 30,4 % | 161 / 348 | 0,46 | 550 | 9,2 | 8,2 |
| 100 Kio 5 | 162 / 522 | 31,0 % | 162 / 342 | 0,47 | 542 | 9,5 | 9,1 |
| témoin 10 Kio | 420 / 776 | 54,1 % | 420 / 496 | 0,85 | 757 | 17,0 | 20,7 |

- « Par seconde » : symboles reçus divisés par la durée. Sans objet pour les textes, finis presque aussitôt.
- `new_symbols_per_s` porte sur les cinq dernières secondes environ de la réception. Pour les textes et les
  10 Kio, cette fenêtre déborde largement la durée : la valeur ne mesure pas le canal.
- Seuls des blocs c6:0 sont décodés ; aucun bloc c2:2, c2:3 ni c4:3 ne l'est, comme le 22.
- Le 22, 85,6 % des blocs c6:0 étaient décodés, et 26,7 symboles arrivaient par seconde après l'accord.

**Constat, sans cause établie.** Quatre prises de 100 Kio sur cinq décodent environ 30 % des blocs c6:0 et 0,45 à
0,47 bloc par état. La prise n° 2 fait mieux (56,3 % et 0,82). Les témoins de texte sont à 61,5 et 63,5 %, soit
0,95 et 0,98 bloc par état ; celui de 10 Kio, à 54,1 % et 0,85. Hypothèse faite en séance : le rendement dépend du
contenu.

**Analyse rendue le même jour (hors dépôt, lecture du code, bilans et simulation).** L'hypothèse du contenu est
écartée : chaque bloc est brouillé avant modulation (`crates/softfec/src/block.rs`, lu dans le code), une
simulation au bord du seuil décode à peu près autant de blocs c6:0 pour des zéros, de l'aléatoire ou un texte
(49,7 %, 53,3 % et 47,2 %), et sur l'appareil 10 Kio aléatoires donnent 54,1 % et la prise n° 2 de 100 Kio 56,3 %.
Le décodage des blocs est le même avec l'ancien et le nouveau récepteur. L'écart avec le 22 vient des réglages
de la webcam (erreur de montage ci-dessus) ; la part de chaque réglage n'est pas connue. L'écart ENTRE prises du
23 (quatre prises à 30 % environ, une à 56 %) reste sans cause établie : distance, netteté ou pose automatique
sont des hypothèses, les bilans n'enregistrent pas ces grandeurs. Pour la prochaine séance : réglages
recommandés vérifiés dans le bilan (1920 × 1080, pose -7, gain 128), téléphone sur un support si possible.

## Verdict par seuil

Les seuils de **durée** sont tenus pour le texte et 10 Kio, malgré un canal dégradé par l'erreur de montage, avec
la réserve de la condition de canal. Pour 100 Kio, le seuil n'est pas tenu et la prise n'est pas concluante.

Seuils et condition de canal écrits dans l'ADR avant la séance. La condition : au moins 70 % des blocs c6:0
montrés sont décodés et, pour les deux grandes tailles, `new_symbols_per_s` atteint 20.

| Contenu | Seuil de durée | Résultat | Condition de canal |
|---|---|---|---|
| texte de 55 octets | 2 s au plus à chaque prise, médiane d'1 s au plus | **tenu**, 5 sur 5 ; médiane 0,035 s | remplie par la prise 4 seulement, sur très peu de blocs (4 à 20 par prise) |
| 10 Kio | 3 s au plus à chaque prise | **tenu**, 3 sur 3 | non remplie (47,4 à 69,2 %) |
| 100 Kio | 20 s au plus à chaque prise | **non tenu**, 0 sur 5 ; non concluant | non remplie (29,7 à 56,3 % ; 8,2 à 14,4 symboles par seconde) |
| témoin, texte de 55 octets | 25 s au moins | **tenu**, 2 sur 2 | non remplie (61,5 et 63,5 %) |

- À la lettre, une prise hors condition de canal devait être écartée et refaite. Seules deux prises de 100 Kio
  l'ont été, sans atteindre la condition.
- Pour les textes et les 10 Kio, la durée est tenue malgré un canal moins bon que prévu. À nombre de symboles
  égal, un canal plus lent allonge la durée, il ne la raccourcit pas (DÉDUIT).
- Pour 100 Kio, le nouveau récepteur a fini avec le nombre de symboles prévu, 401 à 404 stockés pour 400
  nécessaires. C'est le débit du canal qui a manqué. La part due aux réglages de la webcam n'est pas connue.
- **Le gain mesuré à 100 Kio est en symboles** (environ 400 au lieu de 1 024), pas en secondes garanties.
  L'estimation « 15 s » de l'ADR supposait le débit du 22 ; elle n'est pas confirmée.

## À refaire

Toutes les prises sont à refaire avec les réglages recommandés pour webcam : `receive --size 1920x1080 --exposure -7 --gain 128`.
Ce sont ceux du parcours simple pour cette webcam (`apps/desktop/src/main.rs` et
`apps/webcam-rx/src/recommended.rs` : 1920 × 1080 à 30 i/s, pose -7, gain au maximum, ici 128). Le propriétaire
les a remises à plus tard le 2026-12-23 (« non pas maintenant »), sans date.

## Limites

- Une seule séance, un seul téléphone, une seule webcam, téléphone tenu à la main.
- Une à cinq prises par cas ; aucune moyenne n'est donnée.
- Aucun lien n'a été essayé avec le nouveau récepteur. Un lien voyage comme un texte de même taille (DÉDUIT).
- **NOT RUN** : réception d'un petit contenu par le téléphone (écran du PC vers téléphone), iPhone, récepteur
  Web, application Windows installée, 300 Kio, reprise d'une session entre versions sur appareil.

## Défaut trouvé en séance

L'application Android s'arrête quand on lui partage une adresse `content://` qu'elle n'a pas le droit de lire.
Corrigé le même jour (`c660450`, IND-I2-35). VU sur le même téléphone avec deux paquets de débogage : le partage
d'une adresse illisible arrête l'application d'avant ; l'application corrigée affiche le refus, sans arrêt.

Origine des chiffres : seize bilans écrits par l'application Windows sur le poste d'essai, non versés au dépôt.

## Complément du 2026-12-23 au soir

Deux essais séparés, vers 18 h, rapportés par le pilote. Les chiffres des prises par webcam sont relus dans les trois
bilans ; ceux du téléphone ne viennent d'aucun bilan.

### Webcam, application Windows 0.3.2 signée et installée

Montage : sous-commande `receive --size 1920x1080 --exposure -7 --gain 128` ; réglages relus dans chaque bilan
(1920 × 1080, pose manuelle -7, gain 128) ; accord automatique ; téléphone tenu à la main. Émetteur : paquet de débogage du
Galaxy S24+ (Kotlin de `622de3a`, bibliothèques natives de `681052d`), donc pas celui de l'après-midi. Les bilans ne nomment
pas l'exécutable ; le pilote a comparé l'empreinte de l'exécutable installé à celle de l'exécutable signé.

| Prise | Attache (s) | Durée (s) | Symboles reçus | dont avant l'accord | Stockés | Nécessaires | Critère d'IND-I1-39 |
|---|---:|---:|---:|---:|---:|---:|---|
| texte, 55 octets neufs | 23,9 | 0,073 | 10 | 5 | 5 | 1 | voie courte |
| 100 Kio, contenu neuf | 31,3 | 15,077 | 423 | 5 | 403 | 400 | voie courte |
| 100 Kio, déjà reçu l'après-midi (erreur) | 50,8 | sans objet | 15 | 0 | 0 | 400 | ne conclut pas (session reprise) |

| Prise | Blocs c6:0 décodés / montrés | Part | Blocs décodés / états décodés | Rapport | États jamais vus | Symboles reçus par seconde | `new_symbols_per_s` |
|---|---:|---:|---:|---:|---:|---:|---:|
| texte | 4 / 6 | 66,7 % | 4 / 6 | 0,67 | 2 | sans objet | sans objet |
| 100 Kio, contenu neuf | 169 / 200 | 84,5 % | 169 / 146 | 1,16 | 171 | 28,1 | 22,8 |

- Les trois fichiers sont conformes au SHA-256 du manifeste. Tous types confondus, la prise de 100 Kio montre 1 029
  blocs, dont 169 décodés, tous c6:0, comme les autres prises.
- **100 Kio** : seuil de 20 s **tenu** et condition de canal **remplie** (70 % des blocs c6:0 et 20 symboles par seconde), sur
  UNE prise. Le critère en demandait trois.
- **Texte** : seuil de 2 s tenu. Les cinq symboles stockés étaient arrivés avant l'accord : la durée mesure le décodage et la
  vérification. Condition de canal non remplie, sur six blocs seulement.
- **Prise faite par erreur** : le fichier avait été reçu l'après-midi par l'exécutable d'essai `681052d`. La 0.3.2 installée
  a repris sa session (`sessions_resumed` 1, 102 400 octets déjà prouvés) et l'a finie aussitôt. Ce n'est pas une mesure.
- Copie numérotée vue après une vraie réception : `partage (6).txt`.

**Ce qui manque encore au critère** : deux prises de 100 Kio ; les 10 Kio (trois) et quatre textes sous la condition de
canal ; le témoin avec la 0.3.1 publiée ; l'émetteur « non mis à jour ». Aucune date.

### Téléphone, réception depuis l'émetteur Web

Galaxy S24+ tenu à la main, même paquet de débogage, dont la bibliothèque de réception est celle du paquet Android 0.3.5.
Émetteur Web 0.4.0 de vorqalux.com, vitesse Rapide, plein écran, dalle 3200 × 2000 à 120 Hz. Une prise chacun.

| Contenu | Résultat | Fichier daté, après le début de l'émission |
|---|---|---:|
| texte de 55 octets | SHA-256 identique, écran « Texte reçu » | 2,6 s |
| fichier de 10 240 octets | SHA-256 identique, « Fichier reçu », enregistré dans Téléchargements | 1,8 s |

Ces durées comprennent la visée. Elles ne prouvent **aucun gain de temps** : sur ce canal, un chunk entier passe en moins
d'une seconde. Elles prouvent que la réception d'un petit contenu fonctionne sur le téléphone.

Partage ordinaire d'un texte depuis le téléphone, avec le correctif d'IND-I2-35 : l'écran Envoyer s'ouvre et l'émission
démarre (« Envoi partage.txt »), sans arrêt.

**NOT RUN** après ce complément : partage ordinaire d'un fichier lisible par une autre application, iPhone, récepteur Web,
300 Kio ; sur la 0.3.2 installée, « Envoyer vers », désinstallation, « Copié » et « Ouvrir le lien » à l'écran, SmartScreen.
