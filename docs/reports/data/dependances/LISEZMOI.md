# Sorties archivées du contrôle des règles de dépendance (MIG-0, ligne IND-I1-01)

**CALCUL** : lecture des `Cargo.toml`, du `Cargo.lock` et des sources `src/` du workspace racine
par `tools/check_deps.py`, et sortie de `cargo tree` (qui ne compile rien). **TEST** : essais de
l'outil sur des workspaces simulés. Aucune compilation, aucune mesure. Rapport :
`docs/reports/DEPENDANCES_rapport.md`.

Révision git au moment des exécutions : `79df6c4b5b3bb35ace446bf55b984d0270865174` (2026-12-06).
Les entrées lues par l'outil étaient identiques à cette révision (`git diff --stat HEAD` vide sur
les `Cargo.toml`, le `Cargo.lock` et les sources lues). Outil : `tools/check_deps.py`, SHA-256
`8658860a0fd26c09131295e996103d2260348b35a4b4b116ee5a20786b933bd8` (sorties régénérées le
2026-12-07 sur `788007b` augmenté du champ `license` : voir la note du 2026-12-07 (bis), qui donne
la nouvelle empreinte JSON).

| Fichier | Commande (depuis la racine du dépôt) | Code de retour |
|---|---|---|
| `check_deps.txt` | `python -I -X utf8 tools/check_deps.py --format texte --sortie docs/reports/data/dependances/check_deps.txt` | 0 |
| `check_deps.json` | `python -I -X utf8 tools/check_deps.py --format json --sortie docs/reports/data/dependances/check_deps.json` | 0 |
| `check_deps_cargo_tree.txt`, `cargo_tree_normal.txt` | `source tools/env.sh` puis `python -I -X utf8 tools/check_deps.py --cargo-tree --cargo-tree-brut docs/reports/data/dependances/cargo_tree_normal.txt --format texte --sortie docs/reports/data/dependances/check_deps_cargo_tree.txt` | 0 |
| `check_deps_cargo_tree.json` | `python -I -X utf8 tools/check_deps.py --cargo-tree-depuis docs/reports/data/dependances/cargo_tree_normal.txt --format json --sortie docs/reports/data/dependances/check_deps_cargo_tree.json` | 0 |
| `essais_check_deps.txt` | `python -I -B -X utf8 docs/reports/data/dependances/essais_check_deps.py > docs/reports/data/dependances/essais_check_deps.txt` | 0 (28 contrôles sur 28) |
| (aucun fichier) | `python -I -X utf8 tools/check_deps.py --strict` | 1 |
| (aucun fichier) | `python -I -X utf8 tools/check_deps.py --strict --regles DEP-1,DEP-2` | 1 |
| (aucun fichier) | `python -I -X utf8 tools/check_deps.py --strict --regles DEP-2` | 0 |
| (aucun fichier) | `python -I -X utf8 tools/check_deps.py --regles ""` ; `--regles DEP-5` ; `--regles DEP-9` | 2 ; 2 ; 2 |
| (aucun fichier) | `python -I -X utf8 tools/check_deps.py --racine crates/fast/labreplay --cargo-tree --cargo absent` | 2 (racine refusée, cargo non lancé) |

`cargo_tree_normal.txt` est la sortie brute de
`cargo tree -e normal --offline --locked --target all --workspace --prefix depth -f "{p}"`
(cargo 1.100.1) ; ses deux premières lignes (`# commande : …`, `# version_cargo : …`) portent la
commande et la version, le chemin de la racine du dépôt est remplacé par `<racine>` et les
séparateurs sont des `/`. La relecture (`--cargo-tree-depuis`) reporte la commande et la version
dans `check_deps_cargo_tree.json`. Le `Cargo.lock` avait la même empreinte avant et après (SHA-256
`30e722ae524a51f267cf8c5d067f79e742c4e0d95994f699a4e2223ae7e865e8`).

`essais_check_deps.py` construit ses workspaces simulés dans un dossier temporaire du système,
hors du dépôt (seulement des `Cargo.toml` et des `.rs`, jamais de `Cargo.lock`), lance l'outil par
`python -I -B` (aucun fichier `__pycache__` créé) et ne lance jamais cargo. Sa sortie ne contient
aucun chemin. Essais exécutés sous Windows seulement.

Reproductibilité : deux exécutions successives de la commande JSON ont donné le même fichier
(SHA-256 `85cde377fcbffdcb523f282393a88f66c07ef6f510e36f97f4a6e5dc6c033166`). La sortie JSON est
triée et ne contient ni date ni chemin absolu ; elle porte les empreintes de ses entrées
(`entrees.manifestes`, `entrees.sources_dep3`, `cargo_lock.sha256`).

Note du 2026-12-07 : le retrait du tiret cadratin (U+2014), fait ce jour par délégation du
propriétaire, a modifié des commentaires de sources `src/` lues par l'outil. Relancé ce jour sans
cargo (REJEU, arbre de travail non committé), `check_deps.py` rend `check_deps.txt` identique, et
un JSON qui ne diffère de `check_deps.json` que par l'empreinte des sources (`entrees.sources_dep3.sha256`
et `regles.DEP-3.sources.sha256`). Les sorties archivées restent celles de la révision `79df6c4` ;
elles ne sont pas régénérées (régénérées ensuite : note bis).

Note du 2026-12-07 (bis) : après l'ajout de la ligne `license = "Apache-2.0"` aux `Cargo.toml` des
paquets (ligne `IND-I5-19` du backlog), les sorties de ce dossier ont été **régénérées** par les
commandes du tableau ci-dessus (lancées avec `python -I -B -X utf8`), sur l'arbre de travail de la
révision `788007b` augmenté de cet ajout (non committé au moment des exécutions). Codes de retour
identiques à ceux du tableau ; essais : 28 contrôles sur 28. Changent : `check_deps.txt`,
`check_deps.json`, `check_deps_cargo_tree.txt`, `check_deps_cargo_tree.json` (empreintes des 12
manifestes des membres, empreinte des sources lues pour DEP-3 déjà modifiée par le retrait du tiret
cadratin, numéros de ligne de deux constats DEP-3 : `crates/fast/Cargo.toml` l. 21 et
`crates/phy/Cargo.toml` l. 18). Ne changent pas : `cargo_tree_normal.txt`, `essais_check_deps.txt`,
l'outil (SHA-256 `8658860a0fd26c09131295e996103d2260348b35a4b4b116ee5a20786b933bd8`), le `Cargo.lock`
(`30e722ae524a51f267cf8c5d067f79e742c4e0d95994f699a4e2223ae7e865e8`, avant et après), ni aucun
bilan de règle. Deux exécutions successives de la commande JSON ont donné le même fichier (SHA-256
`7477bf7f17fda2a137b0a3d26783c9a1feb33611c272d99a59dcacaa2a95081b`). Détail :
`docs/reports/DEPENDANCES_rapport.md`, note du 2026-12-07.
