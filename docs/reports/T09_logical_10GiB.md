# T09 - 10 Gio logique de bout en bout

**Résultat de SIMULATION LOGIQUE** (`vorqalux logical`, aucun canal optique, aucun matériel). La source est un flux pseudo-aléatoire seedé, généré sur disque puis supprimé.

Commande exacte :

```
VQ_T09_GIB=10 cargo test -p vorqalux --release --test t09_volume -- --ignored --nocapture
```

Commande CLI lancée par le test : `vorqalux logical source_10GiB.bin --store store --loss 0.1 --lanes b --seed 9 --workers 0 --measure-rss --trace trace.jsonl --progress 30 --json`

| Mesure | Valeur |
|---|---|
| Taille | 10737418240 octets (10 Gio) |
| C / K / R | 40960 / 1026 / 257 |
| Pertes | 10 % indépendantes par paquet (graine 9) |
| Voie | B seule |
| SHA-256 attendu (généré en flux) | `430395771fb65ece4e8e65c1125b2ae8b5463f0b087b170492fa5025a8dd4a7c` |
| SHA-256 du fichier final relu | `430395771fb65ece4e8e65c1125b2ae8b5463f0b087b170492fa5025a8dd4a7c` |
| Statut | PASS |
| Slots de B jusqu'à la fin | 1345319504 (3.00 cycles de 448441003 slots) |
| Paquets émis / perdus | 1345319504 / 134524713 |
| Symboles uniques / doublons (RX) | 42027966 / 17194692 |
| Décodages réussis / échecs FEC / échecs Merkle | 40960 / 197 / 0 |
| Génération de la source | 15.7 s |
| Préparation TX (SHA-256 + Merkle) | 11.6 s |
| Transport logique (TX → pertes → RX → finalisation) | 1602.6 s |
| Débit de la simulation logique | 6.4 Mio/s (6699955 octets/s) |
| Durée murale du processus | 1614.7 s |
| Pic de RSS du processus | 30949376 octets (29.5 Mio) |
| Méthode RSS | PowerShell (Get-Process -Id <pid>).PeakWorkingSet64, lu par le processus lui-même en fin d'exécution |
| Lignes de trace JSONL | 54 |

Le débit est celui de la simulation logique sur la machine de développement (émission, récepteur, fsync), pas un débit optique. Le pic de RSS couvre tout le processus (émetteur et récepteur dans le même processus), lu en fin d'exécution : l'émetteur garde l'arbre Merkle (64 octets par chunk), le récepteur 12 octets d'état par chunk et des structures LRU bornées ; aucun des deux ne charge le fichier en RAM.


## Notes complémentaires

- Exécution du 2026-12-02 sur la machine de développement (Windows 11, 32 threads logiques, disque
  `D:`), binaire release. Pendant les premières minutes de ce run, d'autres tests légers
  (T07/T14 en release, clippy, oracles Python) ont tourné en parallèle : la durée murale est
  donc une borne haute pour cette machine (d'autres agents peuvent aussi avoir utilisé la machine).
- Occupation disque observée pendant le run : `file.part` de 10 Gio plus jusqu'à environ 9 Gio de
  segments de symboles temporaires (blocs partiels entre deux visites), compactés à chaque
  chunk vérifié ; plafond par défaut du récepteur 1,5·S + 64 Mio.
- Source et magasin supprimés en fin de test.
