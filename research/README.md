# `research/` : mesures, essais et rapports de recherche

English readers: the integration guides are in [`docs/sdk/en/`](../docs/sdk/en/index.md).

Ce dossier rassemble ce qui sert à mesurer et à étayer ce que le projet affirme. Il ne contient
aucune bibliothèque à intégrer : pour cela, voir [`crates/README.md`](../crates/README.md) et
[`docs/sdk/`](../docs/sdk/README.md).

| Chemin | Contenu |
|---|---|
| [`reports/`](reports) | rapports de recherche et de mesure (`*.md`), leurs images (`img/`) et les pièces versées par campagne (`data/`) |
| [`MATRIX.md`](MATRIX.md) | matrice de qualification : chaque exigence, son état et sa preuve |
| [`lab/`](lab/README.md) | Optical Lab : espace de travail Cargo séparé (`vqlab`, émetteur `lab-tx`), application Android de capture brute, scripts des séances |
| [`tools/`](tools) | scripts des bancs et des essais croisés (`ff1_*`, `ff1h_*`, `mc_rx_phone.sh`, `web_rx_mesure.mjs`), études (`study/`), confort visuel (`confort_visuel/`) |

Les scripts de `tools/` calculent la racine du dépôt à partir de leur propre emplacement et se
lancent depuis n'importe quel dossier, par exemple `bash research/tools/ff1_croise.sh --help`.

## Pièces figées

Ces textes ne se retouchent pas, même quand le dépôt est rangé autrement :

- `reports/data/` : pièces versées telles qu'elles ont servi (scripts, journaux, mesures, extraits)
  et registres préenregistrés des séances (`registre_*.json`), dont l'empreinte SHA-256 a été
  publiée. Les chemins qu'ils citent sont ceux du commit qu'ils nomment.
- Deux sections dont `reports/data/g_seance/registre_G.json` consigne le SHA-256 du texte :
  « ### Rév. j » de [`docs/adr/0013-comparaison-des-architectures-multiresolution.md`](../docs/adr/0013-comparaison-des-architectures-multiresolution.md)
  et « ### R-9 » de [`reports/ARCHITECTURES_plan.md`](reports/ARCHITECTURES_plan.md).
- L'outillage des séances closes H et I (`lab/tools/seanceH/`, `lab/tools/seanceI/`), le script
  `lab/tools/seanceG/conduite_G.sh` et le plan `lab/campaigns/seanceG/plan_G.tsv` (avec l'en-tête
  `ENTETE` de `lab/tools/seanceG/plan_g.py`, qui le reproduit à l'octet) : leurs registres en
  consignent le SHA-256.
- Les modes d'emploi des séances closes : `reports/G_seance_mode_emploi.md`,
  `reports/H_seance_mode_emploi.md`, `reports/I_seance_mode_emploi.md`, `lab/docs/SEANCE_G.md`
  et la procédure de la séance B, `reports/FF1_seanceB_procedure.md`.

Ces pièces attendent l'arborescence d'avant le rangement du 2026-12-17 (labo à la racine du dépôt,
rapports dans `docs/`, scripts de banc dans `tools/`). Pour les rejouer, extraire le commit cité
par leur registre, ou le dernier commit d'avant le rangement : `git worktree add <dossier> <commit>`.

`tools/check_links.py` tient la liste de ces exemptions, avec leur raison.
