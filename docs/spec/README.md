# `docs/spec/` : le kit d'origine

English readers: the integration guides are in [`docs/sdk/en/`](../sdk/en/index.md); the
protocol page is [`protocol.md`](../sdk/en/protocol.md).

Ce dossier contient le kit d'origine du projet : la spécification, ses vecteurs de référence et
les programmes indépendants qui les ont produits. Il a été déplacé d'un bloc depuis la racine du
dépôt le 2026-12-17, sans retouche de contenu. Pour les formats filaires, il prime sur le reste de
la documentation ([`docs/ARCHITECTURE.md`](../ARCHITECTURE.md)).

| Fichier | Contenu |
|---|---|
| [`DOSSIER.md`](DOSSIER.md) | socle de référence : dossier de conception et spécification (profil P0, paquets V1, manifeste, code fontaine) |
| [`RECHERCHE_V2.md`](RECHERCHE_V2.md) | spécification R&D 0.2, extension du protocole de référence |
| [`RECHERCHE_V3.md`](RECHERCHE_V3.md) | spécification R&D 0.3 |
| [`BENCHMARK.md`](BENCHMARK.md) | plan de qualification 0.2 : résultats attendus, pas acquis |
| [`QUALIFICATION_V3.md`](QUALIFICATION_V3.md) | qualification complémentaire 0.3 |
| [`VERIFICATION.txt`](VERIFICATION.txt) | résultats consignés des trois programmes de vérification, et ce qui n'a pas été exécuté |
| [`backlog.csv`](backlog.csv) | liste de travail initiale du kit, figée (elle n'est plus tenue à jour) |
| [`fixtures/`](fixtures) | vecteurs de référence : `v1.json`, `research_v2.json`, `research_v3.json` |
| [`reference_vectors.py`](reference_vectors.py), [`research_vectors.py`](research_vectors.py), [`v3_vectors.py`](v3_vectors.py) | programmes indépendants, bibliothèque standard Python seulement, qui écrivent et revérifient les vecteurs |
| [`SHA256SUMS.txt`](SHA256SUMS.txt) | empreintes SHA-256 des fichiers du kit |

## Vérifier

Depuis la racine du dépôt :

```sh
python docs/spec/reference_vectors.py --check
python docs/spec/research_vectors.py --check
python docs/spec/v3_vectors.py --check
(cd docs/spec && sha256sum -c --ignore-missing SHA256SUMS.txt)
```

`research_vectors.py` importe `reference_vectors.py`, placé dans le même dossier : ne le lancez pas
avec `python -I`. Le manifeste peut nommer des fichiers absents de cette copie, d'où
`--ignore-missing`. Les tests Rust lisent les mêmes vecteurs (`cargo test -p vq-wire --test
fixtures`, `cargo test -p vq-content --test fixtures`).
