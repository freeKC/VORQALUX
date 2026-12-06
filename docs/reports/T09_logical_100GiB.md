# T09 — 100 Gio logique de bout en bout

> Exécuté le 2026-12-03 (4 h 13 à 10 h 52) sur le serveur de calcul `ai1` (Debian, 8 cœurs), sur une
> copie de l'arbre du commit `9911f49` (`VORQALUX_GIT_COMMIT=9911f49`, relu dans la trace). Journal
> brut : `~/vorqalux-v3/logs/t09_100GiB.log` sur ai1 (test terminé `ok` en 23 916,20 s, génération de
> la source comprise). « Machine de développement » ci-dessous désigne ai1, pas le portable. C'est la
> troisième exécution de ce test ; les deux précédentes sont résumées en fin de document. Pendant
> une partie de cette exécution (au plus tôt à partir de 7 h 10), ai1 a aussi servi à d'autres travaux
> du projet (compilation et rejeux du labo, lancés en `nice -n 19` sur 2 fils) : la durée et le
> débit ci-dessous n'ont pas été mesurés sur une machine dédiée.

**Résultat de SIMULATION LOGIQUE** (`vorqalux logical`, aucun canal optique, aucun matériel). La source est un flux pseudo-aléatoire seedé, généré sur disque puis supprimé.

Commande exacte :

```
VQ_T09_GIB=100 cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture
```

Commande CLI lancée par le test : `vorqalux logical source_100GiB.bin --store store --loss 0.1 --lanes b --seed 9 --workers 0 --measure-rss --trace trace.jsonl --progress 30 --json`

| Mesure | Valeur |
|---|---|
| Taille | 107374182400 octets (100 Gio) |
| C / K / R | 409600 / 1027 / 257 |
| Pertes | 10 % indépendantes par paquet (graine 9) |
| Voie | B seule |
| SHA-256 attendu (généré en flux) | `530dd8a2eb25bc398ea2c3e6f886a0dfb55fef43b28c5deb44bb9209a2712daf` |
| SHA-256 du fichier final relu | `530dd8a2eb25bc398ea2c3e6f886a0dfb55fef43b28c5deb44bb9209a2712daf` |
| Statut | PASS |
| Slots de B jusqu'à la fin | 13463708864 (3.00 cycles de 4487905280 slots) |
| Paquets émis / perdus | 13463708864 / 1346319178 |
| Symboles uniques / doublons (RX) | 420749703 / 92415534 |
| Décodages réussis / échecs FEC / échecs Merkle | 409600 / 1623 / 0 |
| Génération de la source | 411.3 s |
| Préparation TX (SHA-256 + Merkle) | 136.7 s |
| Transport logique (TX → pertes → RX → finalisation) | 23365.8 s |
| Débit de la simulation logique | 4.4 Mio/s (4595366 octets/s) |
| Durée murale du processus | 23502.4 s |
| Pic de RSS du processus | 63881216 octets (60.9 Mio) |
| Méthode RSS | /proc/self/status VmHWM |
| Lignes de trace JSONL | 770 |

Le débit est celui de la simulation logique sur la machine de développement (émission, récepteur, fsync), pas un débit optique. Le pic de RSS couvre tout le processus (émetteur et récepteur dans le même processus), lu en fin d'exécution : l'émetteur garde l'arbre Merkle (64 octets par chunk), le récepteur 12 octets d'état par chunk et des structures LRU bornées ; aucun des deux ne charge le fichier en RAM.

## Les trois exécutions

| | 1re (2026-12-02) | 2e (2026-12-02 au 03) | 3e (2026-12-03) |
|---|---|---|---|
| Arbre | `0c84491` | `47920f8` | `9911f49` |
| Statut | PASS | **arrêtée** à 12 % après 8 h | PASS |
| Slots de B | 13 463 711 296 | — | 13 463 708 864 |
| Symboles uniques / doublons | 420 689 414 / 172 475 069 | — | 420 749 703 / 92 415 534 |
| Échecs FEC | 1 837 | — | 1 623 |
| Transport logique | 16 130,4 s | — | 23 365,8 s |
| Débit de la simulation | 6,3 Mio/s | ≈ 22 000 paquets valides/s | 4,4 Mio/s |
| Pic de RSS | 54,6 Mio | — | 60,9 Mio |

- **Deuxième exécution : régression de passage à l'échelle.** Depuis `47920f8`, la boucle de
  `vorqalux logical` appelait `Receiver::snapshot()` tous les 16 slots, et l'instantané
  reconstruisait la carte des chunks en parcourant les 409 600 chunks. Corrigé par le commit
  `9911f49` (carte entretenue par transitions, au plus 512 cellules). Sur ai1, à 100 Gio :
  ≈ 22 000 paquets valides/s avant, 911 000 après (relevé à 180 s de transport).
- **Troisième exécution : 45 % plus longue que la première**, pour le même nombre de slots à
  2 432 près. Deux causes possibles, non départagées : la machine partagée avec d'autres travaux
  pendant la seconde moitié (voir l'en-tête), et les changements du récepteur entre `0c84491` et
  `9911f49` (persistance bornée des fragments, traces). Le débit moyen depuis le début du transport passe
  de 911 000 paquets valides/s (relevé à 180 s) à ≈ 576 000 (5,51 milliards de paquets à 9 713 s
  de processus) puis ≈ 545 000 (11,71 milliards à 21 628 s), relevés de la trace, préparation de
  137 s déduite. Une
  mesure de débit sur machine dédiée reste à faire : NOT RUN.
- Les doublons reçus baissent de 172,5 à 92,4 millions et les échecs FEC de 1 837 à 1 623 entre la
  première et la troisième exécution (même graine, mêmes pertes).
