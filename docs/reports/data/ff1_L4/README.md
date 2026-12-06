# Pièces du lot L4 (transport du profil rapide FF1 en simulation logique, ADR 0012)

Rapport : `docs/reports/FF1_L4_transport.md`. **Aucune pièce n'est une mesure physique** : aucune
trame FF1 n'a encore été filmée par un téléphone. Étiquettes : SIMULATION (pertes tirées, ou motif
réel de pertes rejoué cycliquement), REJEU (le motif lui-même vient du rejeu coset des rafales,
lot des hauts rendements), CALCUL, TEST. Durées murales : PC partagé de 32 fils, d'autres lots
actifs (machine chargée). Tous les fichiers sont en LF.

## Scripts

- `motifs.py` : convertit les motifs réels de pertes par état et par bloc des rejeux du lot des
  hauts rendements (`D:/dev/VORQALUX/work/ff1/HR/<rejeu>/block_pattern.csv` et
  `state_codes.csv`, lecture seule ; méthode figée `a-hist64x2-w8`, `moyenne`, `entier_lot16`,
  permutation `etat-labo`) en motifs simples `rang,blocs,perdus,liste` (un état AFFICHÉ par ligne,
  dans l'ordre d'affichage ; les états jamais vus d'A-r1-main2 réinsérés, tous blocs perdus,
  `*`). Contrôles : ordre des visites identique dans les deux fichiers, longueur des motifs,
  nombre d'états affichés (285, 160, 149, 221).
- `campagne.py` : lance `vorqalux fast-logical --json` en parallèle ; sous-commandes `epsilon`,
  `debit`, `queue`, `criteres`, `d5` (voir l'en-tête du script). La règle D5 (`eps_d5`) est
  copiée de `../ff1_hauts_rendements/net_rates.py`.

## Données

| Fichier | Contenu | Étiquette |
|---|---|---|
| `motifs/<motif>_c<id>.csv` | motifs de pertes : `soir_t8` (rafale du soir, tenue 8, 285 états), `soir_t6` (tenue 6, 160), `r2_t8` (A-r2, cadrage 0,843, 149), `main2_t8` (A-r1-main2, tenue à la main, 221 états dont 24 jamais vus) ; codes 0 à 3 (et 4, expérimental) ; écran 3200 × 2000, M = 20, 2 px | REJEU (coset) |
| `motifs/motifs_resume.csv` | états, états jamais vus, blocs perdus et taux par motif et par code | REJEU |
| `d5_regle.csv` | ε de la règle D5 (3 σ, K = 1 026, K + 2 symboles, pertes indépendantes) | CALCUL |
| `epsilon_balayage.csv` | par taille, fenêtre, code, condition et ε : réussites en UN seul passage (`--max-tours 1`) sur 30 tirages, modèle de comptage (K + 2 symboles distincts) ; états jusqu'au décodage (min, médiane, max) | SIMULATION |
| `epsilon_minimal.csv` | ε minimal (grille) donnant 30 / 30 en un passage, ε D5, écart ; recoupement par `vq-rx` au même ε, en un passage (10 tirages par point à 30 Mio et W = 64 ; 5 tirages sur 8 points de 100 Mio ; colonnes vides : NOT RUN) : réussites, SHA-256 identiques, blocs ouverts, symboles/s (machine chargée) | SIMULATION |
| `debit_utile_c1.csv`, `_c2`, `_c3`, `debit_utile_autres_rafales.csv` | débit UTILE de fichier (octets ÷ durée d'émission jusqu'au décodage complet, `vq-rx`, SHA-256) sur motif réel, par code, ε, fenêtre et cadence | SIMULATION sur motif REJOUÉ |
| `queue_comptage.csv`, `queue_comptage_eps6.csv`, `queue_vqrx.csv` | queue 95 % → fin, états et débit utile pour ρ = 0, 5, 10 % (100 Mio, W = 64 ; ε = 10 % puis 6 % ; modèle de comptage 30 tirages, `vq-rx` 3 tirages) | SIMULATION |
| `criteres_L4.csv` | critères de l'ADR pour L4 : SHA-256 1 Mio, 100 Mio, 1 Gio ; pertes, états perdus, arrivée tardive, doublons et blocs hostiles, reprises du récepteur et de l'émetteur à 15 / 60 / 95 % ; débit d'ingestion | TEST / SIMULATION |

Tirages : pertes indépendantes, graines 1000 à 1029 ; motifs réels, décalage de départ
`⌊i·L/30⌋` (i = 0 … 29, L états du motif), répétition cyclique quand le transfert dure plus que la
rafale. Les motifs `soir_t6` sont rejoués à 19,958 états/s, les autres à 14,946 (A-r2 : 14,83).

## Ajouts de la relecture adverse (2026-12-04)

| Fichier | Contenu | Étiquette |
|---|---|---|
| `seuils_m6.py` | script : seuil de pertes indépendantes couvert par ε en UN passage, réglages S, R, T (m = 3, 4, 6), ε = 6 et 10 %, p = 1 à 6 %, 30 graines (1000 à 1029), modèle de comptage, 30 Mio, W = 128, `--max-tours 1` ; `--recalcule-d5` recalcule seulement la colonne CALCUL | — |
| `seuils_m6.csv` | `code,m,epsilon,pertes_p,tirages,reussites_un_passage,etats_median,epsilon_d5_3sigma` (règle D5 à 3 σ, même formule que `campagne.py`) | SIMULATION + CALCUL |

Lecture des « tirages » sur motif réel : les 30 (ou 10) tirages d'un motif sont 30 DÉCALAGES
circulaires d'une même rafale, pas des tirages indépendants : l'information effective est d'une
rafale par condition (pour le soir, le même nombre d'états à 2 près).
