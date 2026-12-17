# M3 : Transfert physique avec interruption et reprise (essai 2, 4 Mio)

Date : 2026-12-02, 17 h 21 – 17 h 28. Nature de la preuve : **matériel réel**. Verdict : **PASS**
(fichier identique, reprise après arrêt forcé sans rien reperdre), avec un débit médiocre
dont les causes sont identifiées ci-dessous.

## Conditions

Identiques à l'essai 1 (`M3_physique_essai1.md`) sauf : fichier `test-4MiB.bin` (4 194 304 octets
aléatoires, C=16, K=1025, R=257, manifest_id `a460d6b777982fbc…`), trace JSONL activée,
téléphone tenu à la main (portrait puis paysage après la reprise). HDR toujours actif.
Commande : `vorqalux-tx.exe send test-4MiB.bin --display 1 --lanes bhvd --seconds 600 --report essai2_tx.json`.

Pièces : `data/m3_essai2_trace_avant_arret.jsonl`, `data/m3_essai2_trace_apres_reprise.jsonl`
(traces du récepteur, une ligne par seconde et par voie), `data/m3_essai2_tx.json`.

## Résultat

| Preuve | SHA-256 |
|---|---|
| Fichier source (PC) | `8b0f152f3ca46a41189f7df3c919911ac396e02ec201925f47fab7a008c1cc22` |
| `final/test-4MiB.bin` sur le téléphone (`sha256sum` sur l'appareil) | identique |
| Flux relu par `adb exec-out run-as … cat`, `sha256sum` sur le PC | identique |
| Écran « Fichier vérifié » de l'application, et copie exportée par « Enregistrer… » relue | identique (affiché) |

## Chronologie

| Heure | Événement |
|---|---|
| 17:21:36 | ouverture de la caméra (début de la première trace) ; verrouillage de l'écran après 4,35 s |
| 17:23:07,9 | **`adb shell am force-stop com.vorqalux.receiver`** en pleine réception : 7 chunks sur 16 vérifiés (1,75 Mio, 43,8 %), 4 partiels, 9 973 symboles uniques reçus |
| 17:23:15 | relance de l'application : elle revient d'elle-même en réception, affiche « 7 vérifiés / 16 » et « 7 partiels » sur la même ligne, « Repris du disque : 1,75 Mio » |
| 17:27:39 | événement `complete`, statut PASS, 261,6 s après le début de la seconde trace |

Durée totale du premier verrouillage à la fin : environ 5 min 58 s, soit 11,7 ko/s utiles en
moyenne (unité corrigée le 2026-12-07, voir la note en fin de rapport ; l'application affiche 8,70 Kio/s pour la seule partie reprise : 2,25 Mio en 4 min 24 s).
Minimum théorique sans perte : 16 × 1025 symboles à 157,5 symboles/s = 104 s.

## Pourquoi c'était lent (lecture des traces)

1. **Queue du carrousel séquentiel.** Le dernier chunk a attendu de 17:25:59 (15/16) à 17:27:39,
   dont 70 s consécutives sans un seul symbole nouveau (6 311 symboles uniques de t = 166 s à
   t = 230 s) alors que 540 paquets valides par voie et par seconde arrivaient : l'émetteur
   rediffusait des blocs déjà complets. Chaque voie de détail reste 28,5 s sur un bloc
   ((K+R)·8 paquets à 360 paquets/s) ; un bloc manqué ne repasse qu'au tour suivant. Pour un
   fichier de C chunks, ce délai croît comme C.
2. **Symbole perdu dès qu'un de ses 8 fragments manque.** Avant l'arrêt forcé, le taux d'échec
   Reed-Solomon par paquet était de 1,2 % (B), 6,8 % (H), 5,1 % (V), 3,5 % (D), et le récepteur
   n'a tiré que 9 973 symboles uniques de 168 053 paquets valides (21 000 symboles en équivalent
   brut). Un symbole exige ses 8 fragments : à 4 % de pertes par paquet, 0,96⁸ ≈ 72 % seulement
   des symboles aboutissent en un passage.
3. **Exposition automatique à 20,0 ms** pendant tout l'essai. Les états des voies de détail durent
   50 ms et la caméra prend une image toutes les 33,3 ms : avec 20 ms de pose, une rangée de
   tuiles n'a une pose entièrement contenue dans un état que dans 30 ms sur 33,3. La pose longue
   ajoute du flou de bougé : après la reprise (téléphone repris en main, paysage), 20 à 30 % des
   paquets de **toutes** les voies ont échoué pendant 80 s, puis 0 à 5 % dès que le téléphone
   était stable.
4. Émetteur : 119,1 Hz en moyenne, 163 présentations en retard (intervalle maximal 115 ms),
   des compilations tournant en parallèle sur le portable.

## Ce que l'essai établit

- La reprise persistante fonctionne sur le matériel après un arrêt brutal : chunks prouvés
  conservés (`commits.log`), fragments et symboles partiels rechargés, aucune retransmission
  demandée (il n'existe aucun canal pour le faire).
- Le démodulateur tient jusqu'à 100 % de paquets valides sur les quatre voies (549 paquets/s
  par voie, soit 18 tuiles × 30 i/s) quand le téléphone est immobile, y compris HDR actif.

## Suites décidées

Ordonnancement entrelacé côté émetteur (les paquets portent bloc et ESI : le récepteur n'a pas
à connaître l'ordre), plafonnement de l'exposition côté récepteur, et protection contre la
perte d'un fragment parmi huit. Transfert de 100 Mio : NOT RUN, reporté après ces corrections.

## Relecture après analyse des traces (addendum du 2026-12-02)

Trois études faites après l'essai (`M4_etude_fragments.md`, `M4_ordonnancement.md`,
`research/lab/docs/RESONANCE.md`) corrigent les explications 2 et 3 ci-dessus. Le texte d'origine est
laissé tel quel ; c'est cet addendum qui fait foi.

- **Les taux de 1,2 % à 6,8 % sont des taux d'échec par capture, pas par paquet émis.** Un état
  de la voie B est photographié environ trois fois, un état de détail une fois et demie : une
  capture ratée n'est pas un paquet perdu. Le calcul « 0,96⁸ ≈ 72 % » ne s'applique donc pas à
  ces chiffres. Les traces de l'essai ne donnent pas la perte par paquet émis.
- **La fragmentation n'explique pas la lenteur de cet essai.** Rejeu calibré (simulation, une
  seule réalisation) : environ 92 % des paquets émis reçus pendant le temps verrouillé et
  environ 91 % des symboles complets, parce que les échecs touchent des rangées entières de
  tuiles et des captures redondantes. Un modèle à pertes indépendantes est rejeté par les
  données. La cause dominante est la **première** : l'ordre séquentiel du carrousel (queue de
  103 s sur 364 s une fois les deux traces recalées : 15/16 à 260,9 s, 16/16 à 363,8 s).
- **Débit moyen recalculé sur la même base de temps : 4 096 Kio / 363 s = 11,3 Kio/s** (et non
  11,7).
- **Exposition.** L'hypothèse « un état sur deux sans pose propre sur ≈ 47 % des phases » est
  réfutée telle quelle : 20 % des phases avec une transition instantanée, et le démodulateur
  décode aussi des poses mixtes. Les paliers mesurés (1/3 des captures de détail, B à 0 % ou à
  2/9) sont déterministes et n'ont coûté que des captures redondantes : pendant un palier,
  146,8 symboles uniques/s ont été reçus pour 146,6 émis. Une pose de 12 ms au plus à 30 i/s
  supprime toute dépendance à la phase pour les cadences de P0 (calcul, à mesurer au labo).
- **Suites réalisées** : ordonnancement par fenêtre conjointe (ADR 0010), pose plafonnée et
  diagnostics par tuile dans le récepteur. La « protection d'un fragment parmi huit » n'est
  **pas** retenue : les parités par symbole allongent le transfert de 25 à 36 % en simulation.

## Correction d'unité (note du 2026-12-07)

La chronologie (l. 35) écrivait « 11,7 Kio/s utiles en moyenne ». Cette valeur est en ko/s
décimaux : 4 194 304 octets / 358 s / 1 000 = 11,7 ko/s (CALCUL), depuis le premier
verrouillage ; en Kio/s sur la même base, 4 096 Kio / 358 s = 11,4 Kio/s, et 11,3 Kio/s sur
363 s depuis l'ouverture de la caméra, base retenue dans l'addendum ci-dessus et dans
`M4_etude_fragments.md` (l. 319 à 324). Seule l'unité a été corrigée, par délégation du
propriétaire : les durées et le nombre d'octets mesurés ne changent pas (MESURE inchangée).

Même date, autre retouche, typographique : le tiret cadratin (U+2014) du champ `display` de
`data/m3_essai2_tx.json` (bilan de l'émetteur) a été remplacé par un trait d'union. Le bilan archivé
n'est donc plus identique octet pour octet au fichier écrit par l'émetteur ; aucune valeur n'a changé.
Le fichier d'origine reste dans l'historique du dépôt (commit `c694979` et antérieurs).
