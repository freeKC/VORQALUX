# Contrôle des règles de dépendance DEP-1 à DEP-5 : ligne de base de MIG-0

Date : 2026-12-06. Cadre : lot I1-0 de la piste INDUSTRIALISATION, ligne `IND-I1-01` de
`docs/backlog.csv`, étape MIG-0 de `docs/product/SDK_ARCHITECTURE.md` (§ 5 règles, § 17 plan),
livrable 2 du premier lot de `docs/product/INDUSTRIALIZATION_ROADMAP.md` (§ 6.3).

Étiquettes : **CALCUL** pour tout résultat de l'outil (lecture de fichiers, aucune exécution du
moteur) ; **TEST** pour les essais de l'outil lui-même ; **NOT RUN** pour ce qui n'a pas tourné.
Rien n'a été compilé (ni `cargo build`, ni `cargo check`, ni `cargo test`) ; `cargo tree` ne
compile rien. Aucun code Rust ou Kotlin, aucun format, registre ou identifiant n'a été modifié.

Révision : `79df6c4b5b3bb35ace446bf55b984d0270865174` (`git rev-parse HEAD` au moment des
exécutions, identique avant et après). L'arbre de travail portait des modifications d'un autre
lot (`crates/fast/labreplay/**`, rapports et outils de la séance G) ; aucune ne touche une entrée
de l'outil : `git diff --stat HEAD` est vide sur le `Cargo.toml` racine, le `Cargo.lock`, les
`Cargo.toml` des membres et les dossiers `src/` lus. Empreintes des entrées (SHA-256) :
`Cargo.lock` `30e722ae…7e865e8`, sources lues pour DEP-3 (98 fichiers, empreinte combinée)
`11ea856f…86776f`, outil `tools/check_deps.py` `8658860a…b933bd8` (valeurs complètes dans
`research/reports/data/dependances/`).

Pièces : `tools/check_deps.py` (outil) ; `research/reports/data/dependances/` (sorties texte et JSON,
sortie brute de `cargo tree`, script d'essais `essais_check_deps.py` et sa sortie, `LISEZMOI.md`
avec les commandes et les codes de retour).

Note du 2026-12-07 : la ligne `license = "Apache-2.0"` a été ajoutée ce jour, juste après `name`,
aux `Cargo.toml` des paquets (ligne `IND-I5-19` du backlog, point L35 de
`docs/product/OPEN_SOURCE_STRATEGY.md`), dont les 12 membres du workspace racine lus par l'outil.
Les sorties de `research/reports/data/dependances/` ont été régénérées le même jour par les commandes
du `LISEZMOI.md` (CALCUL, mêmes codes de retour, essais 28 sur 28). Changent : les empreintes des
12 manifestes des membres (`entrees.manifestes` ; le `Cargo.toml` racine n'a pas changé), et les
numéros de ligne des deux constats DEP-3 « dépendance `rayon` » qui pointent un `Cargo.toml`,
décalés d'une ligne par l'ajout (`crates/fast/Cargo.toml` l. 20 devient l. 21, `crates/phy/Cargo.toml`
l. 17 devient l. 18 ; le tableau DEP-3 du § 3 garde les anciens numéros). L'empreinte des
sources lues pour DEP-3 change aussi (`ccd24615…7a26f2c84` au lieu de `11ea856f…86776f`), du fait
du retrait du tiret cadratin déjà committé et non de ce lot : l'outil lancé sur une copie de la
révision `788007b` (avant l'ajout) rend la même empreinte. **Aucune règle ni aucun résultat ne
change** : bilan identique (20 violations, 7 dérogations, 7 admis, 5 remarques), constats
identiques hors des deux numéros de ligne, `cargo_tree_normal.txt` identique octet pour octet,
`Cargo.lock` inchangé (`30e722ae…7e865e8`), outil inchangé. Deux exécutions JSON successives
donnent le même fichier (SHA-256 `7477bf7f…2a95081b` ; voir le § 4 pour l'ancienne valeur).

Note du 2026-12-13 (étape MIG-9e, ligne `IND-I1-21`) : le corps de ce rapport reste la ligne de
base de MIG-0 (révision `79df6c4`) ; seuls ses renvois de ligne vers `SDK_ARCHITECTURE.md` sont
mis à jour : la table de classement des modules de `apps/desktop` (§ 4) est aux l. 193-195 (au
lieu de l. 171-173) et le chiffre de 63 accès `std::fs` de `vq-rx` (§ 10.1) à la l. 556 (au lieu
de l. 414). Dans l'outil, depuis cette étape, la façade `vorqalux-rx` (racine de DEP-2 depuis
MIG-1a) a ses propres motifs pour ses liens admis vers `vq-fast` et `vq-phy` (table `ADMIS_DEP2` :
réexports de réception de la façade, `crates/vorqalux-rx/src/lib.rs` l. 150, 181 et 194, et runtime
descendu à MIG-7a, avec les étapes qui ont changé ces liens : MIG-2, MIG-4, MIG-5, MIG-7) et le
renvoi de `CLASSES_MODULES` est corrigé ; les tables `LEVEES_DEP4` et `CLASSES_MODULES` étaient à
jour depuis MIG-8d (2026-12-11). État de l'outil au 2026-12-13 (CALCUL) : DEP-1 à DEP-4
conformes, aucune violation ni dérogation ; DEP-3 contrôlée en mode strict par `tools/ci.sh`
depuis MIG-9c ; DEP-6 et DEP-7 toujours hors de l'outil (DEP-6 est vérifiée par la compilation
`wasm32-unknown-unknown` sans features des étapes de `tools/ci.sh`, `SDK_ARCHITECTURE.md` § 5).
Les sorties archivées de `research/reports/data/dependances/` ne sont **pas** régénérées par cette
étape (pièces de ce dossier hors de son périmètre) : elles restent celles du 2026-12-07 et ne
décrivent plus le dépôt ; l'essai A6 de `essais_check_deps.py` échoue depuis MIG-7b (il attend le
motif de la clé `crates/rx` → `vq-fast` de `ADMIS_DEP2`, retirée quand `vq-rx` a cessé de
dépendre de `vq-fast`) : à corriger avec la régénération (`IND-I1-21`).

---

## 1. En bref

| Question | Réponse | Étiquette |
|---|---|---|
| Sortie attendue par MIG-0 (`SDK_ARCHITECTURE.md` § 17) : `vq-sched` → `vq-phy`, `vq-fast` ; `vq-rx` → `vq-fast` admis | **Retrouvée** : DEP-1 signale `vq-sched` → `vq-fast` et `vq-sched` → `vq-phy` (directement et par `vq-fast`) ; DEP-2 classe `vq-rx` → `vq-fast` en lien admis | CALCUL |
| DEP-1 (émission sans réception) | 4 violations sur 2 racines de substitution. Pour `vq-sched` : levées par MIG-4 et MIG-5. Pour le paquet `vorqalux-tx` de `apps/desktop` : **aucune étape du plan ne les lève (OUVERT)** ; elles sortent du périmètre de DEP-1 quand le paquet est renommé (MIG-1b) et relèvent alors de DEP-4 | CALCUL |
| DEP-2 (réception sans ordonnancement) | conforme : 0 violation sur `vq-rx` et `vq-ffi` ; 4 liens admis, chacun avec son propre motif, 2 croisements par dépendances de développement seulement (admis par DEP-5) | CALCUL |
| DEP-3 (couches 0 à 2 sans fil, horloge, fichiers, rayon) | 13 groupes en violation (106 lignes de source et 2 dépendances `rayon`), 3 groupes sous dérogation datée (12 lignes) ; `vq-wire`, `vq-fountain`, `vq-softfec` sans constat ; tout est levé à MIG-9 | CALCUL |
| DEP-4 (applications sans moteur) | 3 violations (`apps/desktop` → `vq-sched`, `vq-phy`, `vq-fast`) : **aucune étape du plan ne les lève (OUVERT)** ; MIG-8c ne descend que le runtime, et 6 modules d'interface et 3 modules mixtes gardent des imports directs (§ 3.5). 4 dérogations (CLI de recherche : réexamen à MIG-7, qui n'est pas une levée ; aucune levée prévue, OUVERT). 5 remarques (couche 0 ou outil). `apps/android` hors Cargo, non contrôlée | CALCUL |
| Graphe lu dans les `Cargo.toml` contre `cargo tree` | 31 arêtes internes normales des deux côtés, **identiques** ; `Cargo.lock` cohérent et inchangé | CALCUL |
| Codes de retour | 0 en mode rapport ; `--strict` rend 1 (et 1 avec `--regles DEP-1,DEP-2`, 0 avec `--regles DEP-2`) ; 2 sur règle inconnue, liste vide, `DEP-5` seule, cargo refusé hors de la racine du dépôt | TEST |
| Commande bloquante prévue pour MIG-6 | sur un workspace simulé après MIG-1b, MIG-4 et MIG-5, `--strict --regles DEP-1,DEP-2` rend 0, et les arêtes de l'application de bureau restent signalées par DEP-4 (`essais_check_deps.txt`, 28 contrôles sur 28) | TEST |
| Reproductibilité | deux exécutions JSON successives : fichier identique octet pour octet | TEST |
| Auto-test de l'émetteur de bureau | `selftest.rs` était déjà rangé dans l'interface qui reste dans l'application (audit d'architecture § 4.1) ; ce qui est nouveau, c'est qu'il importe le démodulateur P0 (`apps/desktop/src/selftest.rs` l. 19, ligne relue dans le code) : l'application gardera un besoin de réception après MIG-8c (point ouvert, § 7) | CALCUL |

---

## 2. L'outil

### 2.1 Fonctionnement

`tools/check_deps.py` (Python 3.11, bibliothèque standard seule, `tomllib`) lit le `Cargo.toml`
racine, la liste des membres du workspace et le `Cargo.toml` de chaque membre. Il construit le
graphe des dépendances internes en distinguant les genres (normal, développement, construction),
toutes cibles confondues (`[target.*]` compris), sans features (les dépendances optionnelles ne
comptent que si la feature `default` les active ; aucune crate n'a de feature aujourd'hui). Seules
les dépendances **normales** entrent dans les règles (DEP-5) ; les autres sont listées à part.

Il n'appelle `cargo` que sur demande (`--cargo-tree`) et le refuse (code 2) si `--racine` n'est
pas la racine du dépôt git (`git rev-parse --show-toplevel`) ou si le `Cargo.lock` n'y est pas
suivi (`git ls-files --error-unmatch Cargo.lock`). Il lance `cargo tree` avec
`--offline --locked` et vérifie que l'empreinte du `Cargo.lock` est la même avant et après.
`--cargo-tree-depuis FICHIER` relit une sortie archivée sans lancer cargo.

| Option | Effet |
|---|---|
| (aucune) | rapport lisible sur la sortie standard, toutes règles, code 0 même avec violations |
| `--format json` | sortie JSON stable (clés triées, listes triées, ni date ni chemin absolu, empreintes des entrées) |
| `--sortie FICHIER` | écrit la sortie dans un fichier UTF-8 à fins de ligne LF |
| `--regles DEP-1,DEP-2` | restreint les règles évaluées parmi DEP-1 à DEP-4 ; `DEP-5` est acceptée sans effet (elle s'applique toujours) ; une liste vide ou réduite à `DEP-5` est refusée (code 2) |
| `--strict` | code 1 s'il reste une violation non couverte par une dérogation (usage prévu à MIG-6 : `--strict --regles DEP-1,DEP-2`) |
| `--cargo-tree`, `--cargo-tree-brut F`, `--cargo-tree-depuis F` | confrontation à `cargo tree -e normal --offline --locked --target all --workspace` ; archivage de la sortie brute (commande et version de cargo en tête, racine remplacée par `<racine>`, séparateurs `/`) ; relecture, qui reporte la commande et la version dans le JSON |

Statuts d'un constat : `violation` ; `dérogation` (violation couverte par une dérogation datée,
ignorée par `--strict`) ; `admis` (lien signalé pour mémoire, permis par la règle) ;
`admis-DEP-5` (cible interdite atteinte seulement par une dépendance de développement de la
racine) ; `remarque` (hors de la liste blanche du critère de vérification de DEP-4 mais non
interdite par l'énoncé) ; `exclu-test` (DEP-3 : occurrence dans un élément `#[cfg(test)]`).

Pour chaque constat de DEP-1, DEP-2 et DEP-4, l'outil donne **tous les chemins simples** de la
racine à la cible dans le graphe normal, l'étape MIG qui coupe chaque chemin et la condition de
levée complète (« (MIG-4) et (MIG-5) » : chaque chemin doit être coupé). Si un chemin n'est coupé
par aucune étape, la levée est « aucune étape du plan : OUVERT ». Deux informations sont tenues à
part et ne sont jamais présentées comme une levée : la **sortie du périmètre** d'une racine de
substitution (champ `sortie_du_perimetre`) et l'échéance de **réexamen** d'une dérogation (champ
`reexamen`). Pour DEP-4, l'outil liste aussi les **imports directs** de la crate visée dans les
sources de l'application (hors code de test : fichier, première ligne, nombre de lignes) et, pour
`apps/desktop`, la classe de chaque module dans le plan (runtime descendu à MIG-8c, mixte,
interface qui reste ; d'après `SDK_ARCHITECTURE.md` § 4 l. 193-195, l. 171-173 à la révision
de ce rapport).

### 2.2 Racines de substitution

Les bibliothèques `vorqalux-tx` et `vorqalux-rx` de l'architecture cible n'existent pas : le nom
`vorqalux-tx` est aujourd'hui celui du paquet de l'application de bureau (`apps/desktop/Cargo.toml`
l. 2), et aucun paquet ne s'appelle `vorqalux-rx`. L'outil évalue donc DEP-1 et DEP-2 sur les
paquets qui jouent ces rôles aujourd'hui (`SDK_ARCHITECTURE.md` § 2 à § 4) :

| Règle | Racine | Pourquoi | Condition de maintien |
|---|---|---|---|
| DEP-1 | `vq-sched` (`crates/sched`) | moteur logique d'émission (couche 2), futur cœur de `vorqalux-tx` | toujours (reste sous la façade) |
| DEP-1 | `vorqalux-tx` (`apps/desktop`) | porte le nom et le runtime d'émission | **fait observable** : le paquet du dossier s'appelle encore `vorqalux-tx` et aucune façade `vorqalux-tx` n'existe hors de `apps/` ; le renommage est prévu à MIG-1b |
| DEP-2 | `vq-rx` (`crates/rx`) | moteur logique de réception, futur cœur de `vorqalux-rx` | toujours |
| DEP-2 | `vq-ffi` (`crates/ffi`) | porte le runtime de réception (`crates/ffi/src/session/**`), futur runtime de `vorqalux-rx` | toujours : à MIG-7, le runtime descend sans que `vq-ffi` gagne de dépendance interdite |

Quand la condition de la deuxième ligne cesse de tenir, l'outil écarte la racine (liste
`racines_ecartees` du JSON, avec le motif). Ce n'est **pas une levée** : les dépendances de
l'application à `vq-fast` et `vq-phy` restent, elles sortent du périmètre de DEP-1 et sont
reprises par DEP-4. Le runtime d'émission reste lié à `vq-fast` et `vq-phy` jusqu'à MIG-8c, et
l'auto-test au démodulateur P0 au-delà (`apps/desktop/src/selftest.rs` l. 19).

Dès qu'un paquet `vorqalux-rx` apparaîtra (MIG-1a), ou un paquet `vorqalux-tx` hors de `apps/`
(MIG-1b), l'outil l'ajoute comme racine « façade » sans modification.

Cibles interdites : DEP-1, `vq-rx`, `vq-fast`, `vq-phy` (énoncé), plus `vq-ffi` et `vorqalux-rx`
(crates de réception) ; DEP-2, `vq-sched`, le paquet de `apps/desktop` (runtime d'émission
jusqu'à MIG-8c) et tout paquet nommé `vorqalux-tx`.

### 2.3 DEP-3 : lecture textuelle des sources

DEP-3 porte sur le code et non sur le graphe. L'outil lit les fichiers `src/**/*.rs` des crates
de couches 0 à 2 (`vq-wire`, `vq-content`, `vq-fountain`, `vq-softfec`, `vq-phy`, `vq-fast`,
`vq-sched`, `vq-rx` ; `vq-sim` est un outil hors produit), retire commentaires, chaînes et
caractères littéraux, exclut les éléments sous `#[cfg(test)]` (et les modules déclarés ainsi,
comme `crates/rx/src/tests.rs`) et ceux sous `#[cfg(feature = "fs" | "threads" | "timing" |
"rayon")]`, puis relève quatre catégories : `fils` (`std::thread`, `thread::spawn`,
`thread::scope`…), `horloge` (`Instant::now`, `SystemTime::now`), `fs` (`std::fs`, `fs::…`,
`File::…`, `OpenOptions::…`), `rayon` (`rayon::`, `par_iter`, `par_chunks_mut`…). Il compte deux
unités : les **lignes** distinctes (`nombre`) et les **correspondances** du motif
(`correspondances`, plusieurs par ligne possible). Il signale aussi toute dépendance normale non
optionnelle à `rayon` d'une crate de couches 0 à 2. Les deux dérogations datées du § 5 sont
appliquées : `crates/content/src/prepare.rs` (fils) et `crates/fast/src/ff1/render.rs` (horloge
et rayon), jusqu'à MIG-9.

C'est une lecture textuelle, pas une analyse du compilateur : les limites sont au § 6.

---

## 3. Résultats (CALCUL)

Commande : `python -I -X utf8 tools/check_deps.py` (sorties : `check_deps.txt`, `check_deps.json`).

### 3.1 Graphe interne des dépendances normales

| Paquet (dossier) | Couche cible | Dépendances normales internes |
|---|---|---|
| `vq-wire` (`crates/wire`) | 0 | aucune |
| `vq-content` (`crates/content`) | 0 | aucune |
| `vq-fountain` (`crates/fountain`) | 0 | aucune |
| `vq-softfec` (`crates/softfec`) | 1 | `vq-wire` |
| `vq-phy` (`crates/phy`) | 1 | `vq-wire` |
| `vq-fast` (`crates/fast`) | 1 | `vq-phy`, `vq-softfec`, `vq-wire` |
| `vq-sched` (`crates/sched`) | 2 | `vq-content`, `vq-fast`, `vq-fountain`, `vq-phy`, `vq-wire` |
| `vq-rx` (`crates/rx`) | 2 | `vq-content`, `vq-fast`, `vq-fountain`, `vq-wire` |
| `vq-ffi` (`crates/ffi`) | 3-4 | `vq-content`, `vq-fast`, `vq-phy`, `vq-rx`, `vq-wire` |
| `vq-sim` (`crates/sim`) | outil | aucune |
| `vorqalux` (`apps/cli`) | 5 | `vq-content`, `vq-fast`, `vq-fountain`, `vq-phy`, `vq-rx`, `vq-sched`, `vq-sim`, `vq-wire` |
| `vorqalux-tx` (`apps/desktop`) | 5 | `vq-fast`, `vq-phy`, `vq-sched`, `vq-wire` |

Conforme au tableau du § 2 de `SDK_ARCHITECTURE.md` et au graphe de l'audit d'architecture.

### 3.2 DEP-1 : 4 violations

| Racine → cible | Chemins complets | Levée |
|---|---|---|
| `vq-sched` → `vq-fast` | `vq-sched → vq-fast` | MIG-4 (`vq-sched` dépend de `vq-ff1`) |
| `vq-sched` → `vq-phy` | `vq-sched → vq-phy` ; `vq-sched → vq-fast → vq-phy` | (MIG-4) et (MIG-5) : MIG-5 coupe le premier (`vq-sched` dépend de `vq-p0`), MIG-4 le second |
| `vorqalux-tx` (app) → `vq-fast` | `vorqalux-tx → vq-fast` ; `vorqalux-tx → vq-sched → vq-fast` | **aucune étape du plan : OUVERT** (MIG-4 coupe le second chemin, rien ne coupe le premier) ; sortie du périmètre de DEP-1 à MIG-1b, constat repris par DEP-4 |
| `vorqalux-tx` (app) → `vq-phy` | 4 chemins : directement, par `vq-fast`, par `vq-sched`, par `vq-sched → vq-fast` | **aucune étape du plan : OUVERT** (MIG-5 et MIG-4 coupent les chemins passant par `vq-sched`, rien ne coupe les deux premiers) ; sortie du périmètre de DEP-1 à MIG-1b, constat repris par DEP-4 |

Admis par DEP-5 : `vorqalux-tx [dev] → vorqalux → vq-rx` (l'essai croisé `tests/ff1_croise.rs`
passe par la bibliothèque de la CLI).

Lecture : pour `vq-sched`, le constat est exactement celui qu'annonce MIG-0. Pour le paquet de
l'application, la sortie du périmètre à MIG-1b ne dit rien de la future façade : son graphe
prévu (`vq-sched`, `vq-p0`, `vq-ff1`, § 3) ne pourra être contrôlé qu'à sa création, et MIG-6
rendra DEP-1 bloquante après MIG-4 et MIG-5. L'essai C de `essais_check_deps.py` (TEST) montre
sur un workspace simulé que, une fois le paquet renommé, la façade créée et `vq-sched` sans
`vq-fast` ni `vq-phy`, DEP-1 est conforme et `--strict --regles DEP-1,DEP-2` rend 0, tandis que
DEP-4 garde les trois arêtes de l'application.

### 3.3 DEP-2 : conforme

Aucune cible interdite dans le graphe normal de `vq-rx` ni de `vq-ffi`. Liens admis (signalés
pour mémoire), chacun avec un motif relu dans le code :

| Racine → cible | Chemins | Motif |
|---|---|---|
| `vq-rx` → `vq-fast` | `vq-rx → vq-fast` | `StateDecoded` (sortie du décodeur FF1) importée par `crates/rx/src/ff1.rs` l. 21 et prise par `Ff1Ingest::ingest_state` l. 204, définie dans `crates/fast/src/ff1/decode.rs` l. 128 ; le lien reste jusqu'à MIG-7 |
| `vq-rx` → `vq-phy` | `vq-rx → vq-fast → vq-phy` | atteint seulement par `vq-fast` ; aucun import `vq_phy` dans `crates/rx/src` |
| `vq-ffi` → `vq-fast` | direct ; par `vq-rx` | runtime de réception FF1 de `vq-ffi` : `Ff1Realtime` importé par `crates/ffi/src/session/fast/mod.rs` l. 55, `StateDecoded` par `crates/ffi/src/session/fast/ingest.rs` l. 23 |
| `vq-ffi` → `vq-phy` | direct ; par `vq-fast` ; par `vq-rx → vq-fast` | réception P0 de `vq-ffi` : `Demodulator` importé par `crates/ffi/src/session/mod.rs` l. 47 |

Croisements par les seules dépendances de développement (admis par DEP-5) :
`vq-rx [dev] → vq-sched` ; `vq-ffi [dev] → vq-sched` et `vq-ffi [dev] → vorqalux → vq-sched`.

À noter : `vq-fast`, admis sous la réception, contient aujourd'hui le rendu FF1
(`crates/fast/src/ff1/render.rs`), donc du code d'émission, et `vq-phy` le modulateur P0 ; ce
sont des crates de format au sens de DEP-2 après MIG-4 et MIG-5 (`vq-ff1`, `vq-p0`), pas des
runtimes d'émission.

### 3.4 DEP-3 : 13 groupes en violation, 3 sous dérogation

| Crate | Catégorie | Lignes | Où (fichier : lignes) | Statut |
|---|---|---|---|---|
| `vq-content` | fils | 1 | `prepare.rs` : 168 (`thread::scope`) | dérogation jusqu'à MIG-9 |
| `vq-content` | fs | 3 | `d1.rs` : 288 ; `prepare.rs` : 3, 111 | violation |
| `vq-fast` | dépendance `rayon` | 1 | `Cargo.toml` l. 20 | violation |
| `vq-fast` | fils | 3 | `ff1/realtime.rs` : 89, 888, 1213 | violation |
| `vq-fast` | horloge | 4 | `ff1/render.rs` : 347, 368, 380, 382 | dérogation jusqu'à MIG-9 |
| `vq-fast` | horloge | 34 | `ff1/decode.rs` (6), `ff1/front.rs` (6), `ff1/realtime.rs` (16), `front.rs` (6) | violation |
| `vq-fast` | rayon | 7 | `ff1/render.rs` : 42, 120, 234, 360, 372, 373, 464 | dérogation jusqu'à MIG-9 |
| `vq-fast` | rayon | 7 | `ff1/decode.rs` : 17, 170, 171 ; `par.rs` : 11, 45, 58, 74 | violation |
| `vq-phy` | dépendance `rayon` | 1 | `Cargo.toml` l. 17 | violation |
| `vq-phy` | fs | 3 | `frame/replay.rs` : 14, 81, 128 | violation |
| `vq-phy` | horloge | 5 | `demod.rs` : 485, 523, 529, 579, 609 | violation |
| `vq-phy` | rayon | 4 | `demod.rs` : 37, 597, 614, 625 | violation |
| `vq-rx` | fils | 2 | `decode.rs` : 19, 280 | violation |
| `vq-rx` | fs | 41 | `session.rs` (14), `store.rs` (19), `receiver.rs` (4), `commits.rs` (3), `util.rs` (1) | violation |
| `vq-sched` | fils | 2 | `pipeline.rs` : 15, 66 | violation |
| `vq-sched` | fs | 2 | `session.rs` : 3, 357 | violation |

Chemins relatifs au dossier `src/` de chaque crate (sauf `Cargo.toml`, à la racine de la crate).
Les correspondances égalent les lignes partout, sauf `vq-content` fs (4 correspondances sur 3
lignes) et `vq-rx` fs (42 sur 41). Exclus comme code de test (non comptés) : `vq-phy` fs
8 lignes, `vq-rx` fs 13 lignes et 14 correspondances (dont `crates/rx/src/tests.rs`), `vq-sched`
fs 4 lignes. `vq-wire`, `vq-fountain` et `vq-softfec` : aucun constat. Aucun `SystemTime::now`.
Toutes les levées : MIG-9 (features `fs`, `threads`, `rayon`, `timing`, horloge injectée).

Recoupement avec le texte de `SDK_ARCHITECTURE.md` (CALCUL contre lecture) : les 38
`Instant::now` de `crates/fast/src`, dont 4 dans le rendu et 34 dans la réception, et les 5 de
`crates/phy/src/demod.rs` (§ 4, § 16) sont retrouvés à l'unité ; les fils de
`ff1/realtime.rs`, `vq-rx/decode.rs`, `vq-sched/pipeline.rs` et le `std::fs` de
`TxSession::open` (§ 16) aussi. Le `std::fs` de `vq-rx` est retrouvé dans les mêmes fichiers,
**mais pas à l'unité** (quatrième écart ci-dessous). Écarts au texte, sans conséquence sur le
plan (tous levés à MIG-9) :

1. `crates/content/src/d1.rs` l. 288 (`build_fixed_file` ouvre un fichier) n'est pas cité au
   § 16 ;
2. le rendu FF1 utilise rayon sur 7 lignes (l. 360 et 464 en plus des lignes citées au § 4) ;
3. rayon sert aussi hors du rendu dans `vq-fast` (`ff1/decode.rs`, `par.rs`) ;
4. **`std::fs` de `vq-rx`** : `SDK_ARCHITECTURE.md` l. 556 (§ 10.1 ; l. 414 à la révision de ce
   rapport) et l'audit d'architecture (§ 8.1)
   donnent 63 occurrences (`store.rs` 33, `session.rs` 19, `commits.rs` 11), sans dire la
   méthode de comptage. L'outil compte, commentaires et chaînes retirés, 41 lignes et
   42 correspondances hors test, plus 13 lignes et 14 correspondances de test, soit 54 lignes et
   56 correspondances ; par fichier, en correspondances : `store.rs` 19 hors test + 6 de test,
   `session.rs` 14, `commits.rs` 3 + 5, `receiver.rs` 4, `util.rs` 2, `tests.rs` 3. Les unités
   diffèrent (lignes distinctes et correspondances d'un motif fixé, contre occurrences d'un
   motif non publié) et le chiffre de 63 n'a pas été reproduit : par exemple
   `grep -oE 'fs::|\bFile\b|OpenOptions'` sur les sources brutes, commentaires compris, donne
   30, 21 et 11 pour ces trois fichiers (CALCUL, commande lancée à la main, non archivée). Les
   deux comptes désignent les mêmes fichiers ; la différence n'est pas expliquée plus avant.

### 3.5 DEP-4 : 3 violations, 4 dérogations, 5 remarques

| Application → cible (couche) | Statut | Levée |
|---|---|---|
| `vorqalux-tx` (`apps/desktop`) → `vq-sched` (2), `vq-phy` (1), `vq-fast` (1) | violation | **aucune étape du plan : OUVERT**. MIG-8c ne descend que les 9 modules du runtime d'émission (§ 4) ; les modules d'interface et les modules mixtes gardent des imports directs (ci-dessous). Il faudrait en plus migrer ces imports vers `vorqalux-tx` (étape non numérotée) et scinder les modules mixtes (sans numéro, sauf `fast_args` à MIG-8a) |
| `vorqalux` (`apps/cli`) → `vq-sched`, `vq-rx` (2), `vq-phy`, `vq-fast` (1) | dérogation transitoire de la CLI de recherche | **aucune étape du plan : OUVERT** ; **réexamen** à MIG-7 (date de réexamen décidée par délégation, § 5, qui n'est pas une levée) |
| `vorqalux` → `vq-wire`, `vq-content`, `vq-fountain` (0), `vq-sim` (outil) ; `vorqalux-tx` → `vq-wire` (0) | remarque | hors de la liste blanche du critère de vérification, non interdites par l'énoncé |

Imports directs de `apps/desktop` relevés par l'outil (hors code de test ; fichier : première
ligne ; classe du module d'après `SDK_ARCHITECTURE.md` § 4 l. 193-195 (l. 171-173 à la révision
de ce rapport) et l'audit d'architecture
§ 4.1). Les lignes citées ont été relues dans le code.

| Classe | `vq_sched` | `vq_phy` | `vq_fast` |
|---|---|---|---|
| interface (reste dans l'application) | `app.rs` l. 20, `gui.rs` l. 13, `main.rs` l. 71, `selftest.rs` l. 23 | `gpu.rs` l. 14-16, `overlay.rs` l. 6, `selftest.rs` l. 19 (`vq_phy::demod`) | aucun |
| mixte (scission sans numéro d'étape) | `broadcast.rs` l. 39 | `broadcast.rs` l. 38, `layout.rs` l. 8-9 | aucun |
| mixte (`fast_args`, types de réglage à MIG-8a, analyse CLI qui reste) | `fast_args.rs` l. 30 | aucun | `fast_args.rs` l. 28-29 |
| runtime (descend à MIG-8c) | `cadence.rs` l. 9, `emission.rs` l. 30, `fast_offscreen.rs` l. 40, `fast_prod.rs` l. 40, `offscreen.rs` l. 15, `prepare.rs` l. 11, `txlog.rs` l. 27 | `cadence.rs` l. 8 | `fast_offscreen.rs` l. 39, `fast_prod.rs` l. 38 |

Lecture : après MIG-8c, l'application de bureau dépendrait encore de `vq-sched` par 6 fichiers
(dont 4 d'interface) et de `vq-phy` par 5 fichiers (dont 3 d'interface) ; pour `vq-fast`, il ne
resterait que `fast_args.rs`, selon ce que MIG-8a laissera dans la partie CLI. L'import de
`vq_fast` dans `fast_gpu.rs` (l. 190) est dans un module de test (l. 186) et n'est pas compté.

Non contrôlée : `apps/android` (Gradle, hors workspace Cargo ; elle consomme `vq-ffi` par JNI).

Fait relevé dans le code pour `apps/desktop` → `vq-phy` : `apps/desktop/src/selftest.rs` l. 19
importe `vq_phy::demod::{CaptureStatus, DemodConfig, Demodulator}` hors code de test (le module
est déclaré dans `apps/desktop/src/main.rs` l. 60 et appelé par `apps/desktop/src/app.rs`
l. 256). `selftest.rs` était déjà rangé dans l'interface qui reste dans l'application (audit
d'architecture § 4.1) ; ce qui est nouveau, c'est que l'auto-test de rendu démodule sa propre
capture : l'application garde donc, après MIG-8c, un besoin de réception P0.

### 3.6 DEP-5 : dépendances non normales, ignorées

Arêtes internes de développement : `vorqalux-tx → vorqalux`, `vq-ffi → vorqalux`,
`vq-ffi → vq-sched`, `vq-ffi → vq-sim`, `vq-phy → vq-sim`, `vq-rx → vq-sched`. Aucune dépendance
de construction interne. Aucune dépendance par chemin hors du workspace dans les membres.

### 3.7 Cohérence avec le Cargo.lock et confrontation à cargo tree

`Cargo.lock` (version 4) : les dépendances internes de chaque membre (tous genres) y sont les
mêmes que dans les `Cargo.toml` ; aucun écart.

Commande : `source tools/env.sh` puis `python -I -X utf8 tools/check_deps.py --cargo-tree
--cargo-tree-brut research/reports/data/dependances/cargo_tree_normal.txt --format texte --sortie
research/reports/data/dependances/check_deps_cargo_tree.txt` (cargo 1.100.1). L'outil a vérifié que
la racine est celle du dépôt et que son `Cargo.lock` est suivi, puis lancé
`cargo tree -e normal --offline --locked --target all --workspace --prefix depth -f "{p}"` :
31 arêtes internes normales, **identiques** aux 31 arêtes lues dans les `Cargo.toml` ; empreinte
du `Cargo.lock` identique avant et après. La sortie brute archivée porte en tête la commande et
la version de cargo, la racine remplacée par `<racine>` et des séparateurs `/` (aucune barre
inverse dans le fichier). La relecture (`--cargo-tree-depuis`) donne le même résultat et reporte
la commande et la version dans `check_deps_cargo_tree.json`.

---

## 4. Essais de l'outil (TEST)

| Essai | Résultat |
|---|---|
| Deux exécutions JSON successives | même fichier, SHA-256 `85cde377…6c033166` |
| Mode rapport (texte, JSON, avec et sans cargo tree) | code 0 |
| `--strict` (toutes règles) ; `--strict --regles DEP-1,DEP-2` ; `--strict --regles DEP-2` | 1 ; 1 ; 0 |
| `--regles DEP-9` ; `--regles ""` ; `--regles DEP-5` ; `--cargo-tree --racine crates/fast/labreplay` | 2 ; 2 ; 2 ; 2 (« n'est pas la racine du dépôt git », cargo non lancé) |
| Script `essais_check_deps.py` (7 workspaces simulés dans un dossier temporaire hors du dépôt, sans `Cargo.lock`, cargo jamais lancé) | **28 contrôles sur 28 passés** (`essais_check_deps.txt`) : racine `apps/desktop` retenue puis écartée après renommage ; `--strict --regles DEP-1,DEP-2` à 1 avant MIG-4 et MIG-5, à 0 après ; arêtes de l'application reprises par DEP-4 avec levée OUVERT ; façade fautive détectée ; motifs DEP-2 propres à chaque racine ; nettoyage des sources sur un extrait construit à la main (caractère `'{'`, chaîne brute contenant `Instant::now() }`, commentaires imbriqués, durée de vie `'a`, module `#[cfg(test)]` en ligne et `#[cfg(test)] mod autre;`) : seule la ligne 8 du code réel est comptée ; validation de `--regles` ; refus de `--cargo-tree` hors dépôt ; relecture d'un arbre simulé à barres inverses et à barres obliques |
| Exclusions de test dans le dépôt, contrôlées à la main sur trois cas | `crates/phy/src/aruco.rs` l. 83 (module de test ouvert l. 73), `crates/rx/src/commits.rs` l. 342 (fonction `#[cfg(test)]` l. 338), `crates/sched/src/fast.rs` l. 1749 (module de test ouvert l. 1431) |
| `git status --short` avant et après les exécutions, puis `git status --short --ignored` | aucun fichier suivi ou non suivi créé hors de `tools/check_deps.py`, `research/reports/DEPENDANCES_rapport.md` et `research/reports/data/dependances/` ; `Cargo.lock` inchangé. Un fichier ignoré `tools/__pycache__/check_deps.cpython-311.pyc` avait été créé par une première version des essais (import du module) ; il a été supprimé, et les essais lancent désormais l'outil par `python -I -B` |

Les essais simulés tournent sous Windows seulement : la relecture d'une sortie `cargo tree` sous
Linux (séparateurs normalisés par l'outil avant comparaison) est NOT RUN.

---

## 5. Décisions prises dans ce lot

Toutes décidées le 2026-12-06 par délégation du propriétaire, révisables par lui.

1. **Racines de substitution** de DEP-1 et DEP-2 : `vq-sched` et le paquet de `apps/desktop`
   pour l'émission, `vq-rx` et `vq-ffi` pour la réception (§ 2.2), complétées automatiquement
   par les façades quand elles existeront. La racine `apps/desktop` est **conditionnelle** : elle
   n'est gardée que si son paquet s'appelle encore `vorqalux-tx` et qu'aucune façade de ce nom
   n'existe hors de `apps/`.
2. **Cibles interdites étendues** : `vq-ffi` et `vorqalux-rx` ajoutées à la liste de DEP-1
   (crates de réception) ; le paquet de `apps/desktop` ajouté à DEP-2 (runtime d'émission jusqu'à
   MIG-8c). Sans effet sur le résultat d'aujourd'hui.
3. **Dérogation de la CLI de recherche (DEP-4)** listée dans l'outil, avec une **échéance de
   réexamen** à MIG-7 (le § 5 de `SDK_ARCHITECTURE.md` la dit « listée et datée » sans en donner
   l'échéance). Ce réexamen n'est pas une levée : aucune étape du plan ne retire les dépendances
   de la CLI.
4. **DEP-3 couvre rayon** (usages et dépendance normale) en plus des fils, de l'horloge et des
   fichiers, puisque la règle prévoit une feature `rayon` et cite rayon dans ses dérogations.
5. **`--strict` ignore les dérogations et les remarques** ; à MIG-6, la commande bloquante sera
   `python -I -X utf8 tools/check_deps.py --strict --regles DEP-1,DEP-2` (essai C : elle rend 0
   sur un workspace simulé après MIG-1b, MIG-4 et MIG-5).
6. Les dépendances d'une application vers la couche 0 ou un outil sont des **remarques**, pas
   des violations : l'énoncé de DEP-4 ne vise que les couches 1 et 2, seul le critère de
   vérification est plus strict.
7. **DEP-5 ne se sélectionne pas** : elle fixe le périmètre (dépendances normales) de DEP-1 à
   DEP-4 ; `--regles` l'accepte sans effet et refuse une liste qui ne contient aucune règle
   évaluable.

---

## 6. Limites

- DEP-3 est une lecture textuelle : macros non développées ; un type maison nommé `File` serait
  compté ; les lignes `use std::fs` comptent comme les appels ; attribut `#[path]` ignoré ; seules
  les formes `cfg(test)`, `cfg(all(test, …))` et `cfg(feature = "…")` simples sont reconnues ; un
  `#![cfg(test)]` intérieur exclut tout le fichier. La vérification prévue par le § 5 (règle
  clippy `disallowed_methods`, compilation `wasm32-unknown-unknown`) reste NOT RUN.
- Les imports directs de DEP-4 sont relevés par le motif `vq_<crate>::` sur le texte nettoyé : un
  renommage (`use vq_phy as p;`) ou un chemin écrit autrement ne serait pas vu. La classe des
  modules de `apps/desktop` vient d'une table recopiée de `SDK_ARCHITECTURE.md` § 4 ; un module
  nouveau sort « non classé ».
- Le graphe statique ne voit que les crates du workspace racine : les crates hors workspace
  (`crates/fast/devbench`, `crates/fast/labreplay`, `crates/softfec/labref`, `research/lab/`) et
  l'application Android ne sont pas contrôlées.
- Sans features aujourd'hui, la résolution des features par défaut de l'outil est simple
  (expansion de `default`) ; elle n'a pas été éprouvée sur un vrai jeu de features.
- La confrontation à `cargo tree` porte sur les arêtes **internes** ; les dépendances externes
  transitives ne sont pas comparées.
- DEP-6 (feature `experimental`) et DEP-7 (`unsafe`) ne sont pas couvertes (hors du périmètre de
  MIG-0).
- Les étapes de levée sont celles du plan tel qu'écrit (`SDK_ARCHITECTURE.md` § 17) ; si le plan
  change, les tables `LEVEES_ARETES`, `LEVEES_DEP4`, `CLASSES_MODULES` et `DEROGATIONS_DEP3` de
  l'outil changent avec lui.

---

## 7. Points ouverts

1. **Auto-test de l'émetteur de bureau** (`apps/desktop/src/selftest.rs` l. 19, démodulateur P0) :
   après MIG-8c, l'application gardera un besoin de réception. Voies possibles : dépendre de
   `vorqalux-rx` (ce que DEP-4 admet), sortir l'auto-test vers un outil, ou le garder sous
   dérogation. Non tranché ici ; à reprendre avant MIG-8c.
2. **DEP-4 pour l'émetteur de bureau** : aucune étape du plan ne supprime ses dépendances à
   `vq-sched`, `vq-phy` et `vq-fast`. Après MIG-8c resteront les imports des modules d'interface
   (`app.rs` l. 20, `gui.rs` l. 13, `main.rs` l. 71, `gpu.rs` l. 14-16, `overlay.rs` l. 6,
   `selftest.rs` l. 19 et 23) et des modules mixtes (`broadcast.rs` l. 38-39, `layout.rs`
   l. 8-9, `fast_args.rs` l. 28-30). Il manque au plan une étape « migration des imports de
   l'interface vers `vorqalux-tx` » (réexports ou types de la façade) et la scission numérotée
   des modules mixtes `broadcast`, `fast_window`, `layout`.
3. **Fin de la dérogation de la CLI** : réexamen fixé à MIG-7, mais aucune étape du plan ne retire
   les dépendances de la CLI à `vq-sched`, `vq-phy` et `vq-fast` (outils de recherche : synthèse,
   rejeu, analyse). Statut durable de la CLI de recherche à décider.
4. **Écart de comptage du `std::fs` de `vq-rx`** (§ 3.4, écart 4) : la méthode du chiffre de 63
   n'est pas publiée ; à reprendre si ce chiffre sert à dimensionner le trait `Storage` (§ 10.1).
5. L'intégration en CI (exécution automatique, puis blocage à MIG-6) n'est pas faite : aucun
   fichier de CI n'a été touché.
6. Le relevé des empreintes des sorties figées et des rejeux, autre moitié de MIG-0
   (`SDK_ARCHITECTURE.md` § 17), n'est pas couvert par ce livrable.

---

## 8. Rejouer

Depuis la racine du dépôt :

```sh
python -I -X utf8 tools/check_deps.py                          # rapport lisible, code 0
python -I -X utf8 tools/check_deps.py --format json            # JSON stable
source tools/env.sh
python -I -X utf8 tools/check_deps.py --cargo-tree             # confrontation à cargo tree
python -I -X utf8 tools/check_deps.py --strict --regles DEP-1,DEP-2   # usage prévu à MIG-6
python -I -B -X utf8 research/reports/data/dependances/essais_check_deps.py   # essais simulés
```

Commandes exactes des fichiers archivés et codes de retour : `research/reports/data/dependances/LISEZMOI.md`.
