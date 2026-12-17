# T09 - 1 Gio logique de bout en bout

**Résultat de SIMULATION LOGIQUE** (`vorqalux logical`, aucun canal optique, aucun matériel). La source est un flux pseudo-aléatoire seedé, généré sur disque puis supprimé.

Commande exacte :

```
cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture
```

Commande CLI lancée par le test : `vorqalux logical source_1GiB.bin --store store --loss 0.1 --lanes b --seed 9 --workers 0 --measure-rss --trace trace.jsonl --progress 30 --json`

| Mesure | Valeur |
|---|---|
| Taille | 1073741824 octets (1 Gio) |
| C / K / R | 4096 / 1026 / 257 |
| Pertes | 10 % indépendantes par paquet (graine 9) |
| Voie | B seule |
| SHA-256 attendu (généré en flux) | `6d5009fa79ef3db464e9e118f9d626bfd4411e6f8e6db84fbcab4172889f7524` |
| SHA-256 du fichier final relu | `6d5009fa79ef3db464e9e118f9d626bfd4411e6f8e6db84fbcab4172889f7524` |
| Statut | PASS |
| Slots de B jusqu'à la fin | 134529056 (3.00 cycles de 44844101 slots) |
| Paquets émis / perdus | 134529056 / 13450213 |
| Symboles uniques / doublons (RX) | 4202782 / 1721482 |
| Décodages réussis / échecs FEC / échecs Merkle | 4096 / 15 / 0 |
| Génération de la source | 0.9 s |
| Préparation TX (SHA-256 + Merkle) | 0.8 s |
| Transport logique (TX → pertes → RX → finalisation) | 165.2 s |
| Débit de la simulation logique | 6.2 Mio/s (6497975 octets/s) |
| Durée murale du processus | 177.6 s |
| Pic de RSS du processus | 29044736 octets (27.7 Mio) |
| Méthode RSS | PowerShell (Get-Process -Id <pid>).PeakWorkingSet64, lu par le processus lui-même en fin d'exécution |
| Lignes de trace JSONL | 7 |

Le débit est celui de la simulation logique sur la machine de développement (émission, récepteur, fsync), pas un débit optique. Le pic de RSS couvre tout le processus (émetteur et récepteur dans le même processus), lu en fin d'exécution : l'émetteur garde l'arbre Merkle (64 octets par chunk), le récepteur 12 octets d'état par chunk et des structures LRU bornées ; aucun des deux ne charge le fichier en RAM.


## Notes complémentaires

- Exécution du 2026-12-02 sur la machine de développement (Windows 11, 32 threads logiques, disque
  `D:`), binaire release ; aucun autre test lancé par cet agent pendant la mesure (d'autres agents
  peuvent avoir utilisé la machine au même moment).
- Le volet 10 Gio a aussi été exécuté (`VQ_T09_GIB=10`, même commande) : voir
  `T09_logical_10GiB.md` (PASS, SHA-256 identique, pic de RSS 29,5 Mio).
