# Pièces du lot « hauts rendements » (FF1, ADR 0012)

Rapport : `docs/reports/FF1_hauts_rendements.md`. Étiquettes : TEST, SIMULATION (canal BI-AWGN
synthétique), REJEU (décodage hors ligne d'images réellement filmées, en mode coset : les codes
n'ont jamais été affichés ; ni transfert ni mesure de bout en bout), CALCUL. Sorties complètes
des rejeux hors dépôt : `D:/dev/VORQALUX/work/ff1/HR/` (`soir_r1_c1`, `soir_r1_c23`,
`seanceA_r2`, `seanceA_main2`, `*_flottant`, et, passage du correcteur, `soir_r1_c1_combines`,
`soir_r1_c1_reunies`, `nonreg_A-d1_hr3`, `ideal_hr3`). Tous les fichiers sont en LF.

## Scripts

- `net_rates.py` : débits NET (`table`), validation croisée (`xval`), états incomplets
  (`states`), couverture des états par les images (`obs`), table des codes (`codes`), table D5
  reproduite et étendue (`d5`), chaîne produit (`chain`). Dérivé de `work/wf/net_rates.py` (hors
  dépôt), corrigé :
  1. `m` lu dans `crates/softfec/src/code.rs` (`FF1_CODES`, `FF1_EXPERIMENTAL_CODES`,
     `Ff1CodeSet::symbols_per_block`), contrôlé par `k = 96 + 2 048·m` ; l'ancien script
     DÉDUISAIT `m = (k − 96)/2 048` et prêtait aux LDPC(16128, ·) un `m` approché
     (`⌊(k/8 − 12)/256⌋`, sans conteneur) : ils n'ont plus de NET ici, seulement un taux de blocs ;
  2. états/s = états AFFICHÉS (`analyse/conditions.csv` du labo) ÷ durée corrigée par le journal
     de l'émetteur ; l'ancien script divisait les états ÉVALUÉS par cette durée, ce qui retirait
     les états jamais vus du débit sans les compter dans les pertes `p` qui dimensionnent ε ;
     ici un état affiché non évalué compte pour ses `B` blocs perdus ;
  3. un état affiché deux fois (deux passages du cycle dans la rafale) compte deux fois, comme
     dans `states_displayed` du labo (rejeu `--split-visits`) ;
  4. couverture : ε_D5(p, m), règle de l'ADR 0012 D5 (3 σ, K = 1 026, K + 2 symboles, blocs
     perdus indépendants), qui reproduit les 15 valeurs de la table D5 à 0,1 point près
     (`d5_table.csv`) et l'étend à m = 6, 7, 8 ; NET à ε fixé publié seulement si ε ≥ ε_D5
     (« non couvert » sinon). Le « plancher » p/(1 − p) + 1 point de la première version, plus
     faible que D5 et écarté par l'ADR, n'est plus qu'une colonne indicative ;
  5. borne basse à ε = 10 % = NET(10 %) × q_bas ÷ q (convention de `STATUS.md` et de
     `LAB_seanceA.md` §6.3), q_bas = Wilson 95 % par états (états SUPPOSÉS indépendants, états
     non vus comptés comme grappes nulles), avec le verdict « ε = 10 % couvre-t-il, par D5, des
     pertes égales à 1 − q_bas ? ». La première version publiait brut × q_bas × 0,998 ÷ 1,01
     (ε = 1 % et q_bas non divisé par q), qui n'était pas une borne basse du NET annoncé.
- `pertes.py` : pertes de blocs selon le nombre d'images de l'état.
- `apparie.py` : comparaisons appariées des rejeux de contrôle (« meilleure » contre « moyenne »
  sur les mêmes visites ; visites séparées contre réunies).
- `phase.py` : phase caméra / écran (CALCUL sur `analyse/frames.csv` du labo et `tx_log.jsonl`
  de l'émetteur, aucune image relue).
- `cout_decodage.py` : CALCUL (estimation) des fils arm64 nécessaires au décodage (itérations du
  rejeu, débits mesurés sur le téléphone, `../lab_seance1_20261203/telephone_softfec/speed.csv`,
  minimum des trois points mesurés).
- Non-régression : `../ff1_L3/compare_l1.py` (inchangé).

## Données

| Fichier | Contenu | Étiquette |
|---|---|---|
| `codes.csv` | codes FF1 0 à 6 : n, k, m, charge, blocs, bourrage, symboles par état (M = 20 et 12, 2 px) | CALCUL |
| `d5_table.csv` | ε à 3 σ de l'ADR 0012 D5 reproduit (m = 3, 4, 5) et étendu (m = 6, 7, 8) | CALCUL |
| `softfec_hr_thresholds.csv`, `softfec_hr_floor.csv`, `softfec_hr_floor_50000.csv` | seuils à BLER 1 %, plancher entier / flottant (`softfec_bench ff1 --ids 3,4,5,6`, puis `--ids 3,6 --blocks 2000,50000`) | SIMULATION |
| `softfec_hr_speed_machine_chargee.csv` | débit sur un fil, `entier_lot16` et `bloc_lot16`, PC chargé (sortie `ff1_speed.csv` du banc, renommée) | SIMULATION |
| `ideal_hr.csv` | boucle idéale 3200 × 2000, codes 3 à 6, M ∈ {20, 12} × c ∈ {2, 3}, 200 états (`ff1_bench ideal`) | TEST |
| `compare_A-d1.txt`, `compare_A-r2.txt` | non-régression de `blocks.csv` (A-d1 sans option ; A-r2 restreint, verdict sans objet, voir la note en tête) | REJEU |
| `summary_*.txt` | résumés des rejeux (accord du front avec le labo, options, durée) | REJEU |
| `net_rejeux.csv` | débits NET par rafale, condition, code, étalonnage (figé + sensibilité) et décodeur | REJEU, CALCUL |
| `chaine_produit.csv` | chaîne produit (π FF1, `BlockCodec`, CRC32C) : blocs, non convergés, CRC, ε_D5, NET | REJEU, CALCUL |
| `xval.csv` | validation croisée (moitiés dans l'ordre d'affichage ; choix sur A-r1-main2 appliqué au soir) ; NET NOMINAL à l'ε choisi | REJEU, CALCUL |
| `couverture.csv`, `soir_state_obs.csv` | images, observations complètes, rangées propres et erreur dure par état | REJEU |
| `pertes.csv`, `pertes_etats.csv` | pertes selon le nombre d'images ; états incomplets à 2/3, 3/4, 4/5 | REJEU |
| `apparie_combines.csv`, `apparie_visites.csv` | rejeux de contrôle appariés (meilleure / moyenne ; visites séparées / réunies) | REJEU |
| `phase_soir.csv` | par image : début d'exposition ramené à l'horloge de l'émetteur, état affiché, phase, image entièrement impure ou non (`phase.py`) | CALCUL |
| `soir_state_codes_fige.csv` | rafale du soir, méthode figée, entier : blocs et itérations par état et par code | REJEU |
| `ff1_blocks_soir_*.csv` | chaîne produit (π FF1, `BlockCodec`, CRC32C) sur la rafale du soir | REJEU |
| `cout_decodage.csv` | fils arm64 nécessaires (itérations moyennes, itérations majorées ; débit = minimum des points mesurés) : ESTIMATION | CALCUL |
