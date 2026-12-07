# M3 : Premier transfert physique écran → caméra (essai 1, 1 Mio)

Date : 2026-12-02, 17 h 16 – 17 h 18. Nature de la preuve : **matériel réel** (écran filmé par
la caméra d'un téléphone). Verdict : **PASS**.

## Conditions

| Élément | Valeur |
|---|---|
| Émetteur | `releases/tx-windows/0.1.0/vorqalux-tx.exe` (sha256 dans `SHA256SUMS.txt`, commit `830d937`) |
| Commande | `vorqalux-tx.exe send test-1MiB.bin --display 1 --lanes bhvd --seconds 300 --report essai1_tx.json` |
| Écran | interne `\.\DISPLAY1`, 3200×2000 px, 119,99988 Hz, **HDR actif** (non désactivé pour cet essai), GPU Intel |
| Rendu | échelle 7 px par sous-cellule, canvas 2912×1568 px, voies B+H+V+D, tenues 12 (B) et 6 (H, V, D) |
| Récepteur | `releases/rx-android/0.1.0/vorqalux-receiver-0.1.0-debug.apk` sur Samsung Galaxy S24+ (SM-S926B, Android 17) |
| Capture | caméra arrière 0, 1920×1080 à 30 i/s, mode Auto ; téléphone **tenu à la main, en portrait** |
| Fichier | `test-1MiB.bin`, 1 048 576 octets aléatoires, C=4, K=1025, R=257, manifest_id `105670e45b294d28…` |
| Trace JSONL | non activée (réglage par défaut) |

## Résultat

| Preuve | SHA-256 |
|---|---|
| Fichier source (PC) | `2c06bc94707268d0673e5d2c466dee276ba5b62f40eb59925ea86b2eb0d9d762` |
| `final/test-1MiB.bin` dans le stockage privé de l'application, `sha256sum` exécuté sur le téléphone | `2c06bc94707268d0673e5d2c466dee276ba5b62f40eb59925ea86b2eb0d9d762` |
| Même fichier rapatrié par `adb exec-out run-as … tar`, `sha256sum` sur le PC | `2c06bc94707268d0673e5d2c466dee276ba5b62f40eb59925ea86b2eb0d9d762` |

Le `manifest.bin` enregistré par le récepteur a pour SHA-256 `105670e4…58fba2`, égal au
manifest_id annoncé par l'émetteur. La session contient `commits.log` (432 octets) et le
fichier final de 1 048 576 octets ; aucun fichier temporaire ne subsiste.

## Chronologie observée (captures d'écran du téléphone par adb)

| Instant | Observation |
|---|---|
| ≈ 36 s après le lancement de l'émetteur | état « Réception », 30,0 i/s, 512 Kio vérifiés (2 chunks sur 4), 2 partiels ; fragments nouveaux 19,2 Kio/s ; débit utile moyen affiché 18,3 Kio/s (`img/m3_physique_essai1_e1_3.jpg`) |
| 68 s (temps écoulé affiché par le bandeau de l'émetteur) | 768 Kio vérifiés (3 chunks sur 4), 1 partiel ; débit utile moyen affiché 13,5 Kio/s (`img/m3_physique_essai1_e1_5.jpg`) |
| entre 68 s et 87,6 s | fichier complet et vérifié ; l'utilisateur arrête l'émission (Échap) à 87,57 s |

La durée exacte de réception n'a pas été mesurée (trace désactivée) : elle est comprise entre
68 s et 88 s d'émission, soit un débit utile moyen entre 11,6 et 15,1 Kio/s, pour 29,5 Kio/s
de données source émises en théorie.

## Émetteur pendant l'essai (bilan `essai1_tx.json`)

10 503 présentations en 87,57 s, cadence moyenne 119,929 Hz, 6 présentations en retard,
0 non préparée, intervalles p50 8,33 ms / p99 8,58 ms / max 19,67 ms, CPU 9,9 % d'un cœur.

## Observations

- Verrouillage immédiat de l'écran (contour vert sur les quatre marqueurs) malgré le HDR actif,
  la prise en main et l'orientation portrait (le canvas n'occupe alors qu'environ 1000 px de
  large dans l'image de 1080 px, soit environ 5 px caméra par macro-cellule).
- Le débit utile n'atteint qu'environ la moitié du débit émis ; la répartition des pertes par
  voie n'est pas connue faute de trace.
- La batterie du téléphone est passée de 29,0 °C à 36,6 °C en une douzaine de minutes de
  caméra ouverte : à surveiller pour les transferts longs.

## Non couvert par cet essai

Interruption et reprise, 100 Mio, orientation paysage, écran externe, HDR désactivé, traces par
voie : NOT RUN.

## Note du 2026-12-07 : bilan archivé et tiret cadratin

Le 2026-12-07, par délégation du propriétaire, le tiret cadratin (U+2014) du champ `display` de
`data/m3_essai1_tx.json` (bilan de l'émetteur) a été remplacé par un trait d'union. Le bilan archivé
n'est donc plus identique octet pour octet au fichier écrit par l'émetteur ; aucune valeur n'a changé.
Le fichier d'origine reste dans l'historique du dépôt (commit `c694979` et antérieurs).
