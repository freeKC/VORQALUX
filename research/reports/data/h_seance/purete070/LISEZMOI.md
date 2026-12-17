# Seuil de pureté 0,70 : commande figée pour le volet B de la séance H (DIAGNOSTIC)

**Commande** (figée le 2026-12-10 à 09:55:51, `variante_figee_purete070.txt`) :
`TRAVAIL=<travail> bash <travail>/arc3/scripts/c_prise_purete.sh <nom> <dossier de capture> <fichier émis> [<tx_log.jsonl>]`
`TRAVAIL` obligatoire (dossier de l'enquête G), `FILS` et `OPTIONS` comme `c_prise.sh`. SHA-256 du script :
`98dfee28248ff44614465adbfd05d11f12fed55db597d7e06394c42ee63521c1`.

**Ce qu'elle fait.** Même chaîne que `c_prise.sh` (non modifié) : binaires de `<travail>/arc3` (`vorqalux`
`35ed60bd…`, `ff1-labreplay` `6715e3d5…`), aucune rustine nouvelle, même appel `fast-decode --neighbor-eq`
que sa forme « sans », au seuil 0,95 puis au seuil 0,70 (`VQ_DIAG_PURITY=0.70` seule : ni recalage, ni
pondération) ; avec un `tx_log`, rejeu ff1-run au seuil 0,70 (charges fausses, identité au produit).
**Sorties** (`<travail>/arc3/prises_purete/<nom>/`) : `sans/ref/<nom>/`, `sans/0.70/<nom>/` ; `resume.csv` et
`etats_en_baisse.csv` par `c_prise_resume.py` de `c_prise.sh`, inchangé (statut, fichier au SHA-256
attendu, rangées propres, CRC faux, blocs perdus par type ; seuils `ref` et `0.70`) ; `ff1.csv` ; `journal.txt`.

**Contrôles avant figeage** (`controle/`, 15 min, `k_controle.sh`, `k_compare.py`) :
- GC-E5 : 0,95 INCOMPLETE, 622 blocs `c8:0` perdus (aucun fichier, comme la référence) ; 0,70 PASS, 0
  perdu. GC-E5p : 40 puis 0. GC-E1 : PASS aux deux seuils. GC-E3 : `c2:2` 4 700 puis 4 064 (4 états en
  baisse, 8 blocs), `c2:3` 17 157 puis 16 381. Résultats publiés retrouvés.
- Sortie 0,95 contre `c_prise.sh` « sans » (GC-E1) et `c_decode.sh` « sans » (GC-E5p) : `codes.csv`,
  `types.csv`, `progression.csv`, `sha_fichier.txt` identiques à l'octet ; `etats.csv`, `images.csv`
  identiques hors colonnes de durée ; `summary.json` et `summary.txt` ne diffèrent que par les chemins,
  les durées, le nombre de fils et le pic mémoire (`controle/ecarts_summary.txt`).
- Contre l'étude de pureté (autre construction) sur GC-E5, GC-E5p, GC-E1, GC-E3, aux deux seuils : mêmes
  identités. GC-E3, ff1-run au seuil 0,70 : 0 charge fausse, 0 écart de bloc réel, `fast-decode` identique
  sur 1 161 états ; code 4 par 11 blocs d'écart du seul rejeu en coset, comme les rejeux de G.

**Limites.** Une exécution par prise ; décodage déterministe mais sensible à la limite (bruit d'échelle
des LLR, NOTE_souple § 6) ; ff1-run : `tx_log` requis, 10 à 20 min. Verdict de G et produit inchangés.
