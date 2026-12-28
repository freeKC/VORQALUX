# Implémenter le protocole

Si vous voulez écrire votre propre émetteur ou récepteur, dans le langage de votre choix, cette
page dit où le format est écrit aujourd'hui et comment confronter votre code aux vecteurs du dépôt.
Vous n'avez pas besoin des crates Rust pour cela.

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · [Android](android.md) ·
[Web](web.md) · [Autres plateformes](other-platforms.md) · Protocole · [Référence](reference.md)

## Ce qui est ouvert, et ce qui n'est pas fini

Le code est sous licence Apache-2.0 (chaque crate la déclare ; le dépôt public porte le fichier de
licence). Un transfert ne fait intervenir ni serveur, ni compte, ni clé. Le dépôt
contient un code de référence pour les deux sens, et des vecteurs calculés par de petits programmes
écrits à part de ce code, à partir des documents de conception, avec la seule bibliothèque standard
de Python (plus NumPy et OpenCV pour l'image P0).

Le travail n'est pas fini. La spécification 1.0 est en préparation : un document de travail, en
anglais, est dans [`docs/spec/1.0/`](../../spec/1.0/README.md) depuis le 2026-12-28. D'ici la version
1.0, ce sont les documents ci-dessous et le code qui font référence. Les profils optiques sont expérimentaux et peuvent
changer. Aucun organisme de normalisation n'a rien adopté. Le dépôt ne contient aucune
implémentation indépendante du protocole complet : les programmes indépendants en vérifient des
parties.

## Où le format est décrit

| Couche | À lire | Code qui l'implémente |
|---|---|---|
| Paquets V1, CRC32C, Reed-Solomon | `docs/spec/DOSSIER.md` § 5 | `crates/wire` |
| Manifeste V1 (256 octets), `manifest_id`, étiquette, preuves de Merkle des chunks | `docs/spec/DOSSIER.md` § 6 | `crates/wire/src/manifest.rs`, `crates/content` |
| Code fontaine (RaptorQ, RFC 6330) et carrousel | `docs/spec/DOSSIER.md` § 7, `docs/adr/0010-ordonnancement-fenetre-conjointe.md` | `crates/fountain`, `crates/sched` |
| Profil optique FF1 : trame, bandeau, cellules, blocs LDPC | `docs/adr/0012-profil-rapide-binaire-dense-ldpc.md`, `research/reports/FF1_L3_format.md` | `crates/vq-ff1` (émission), `crates/fast` (réception) |
| Codes LDPC | `docs/adr/0011-fec-souple-par-blocs-ldpc.md` | `crates/softfec` |
| Profil optique P0 (plus ancien) | `docs/spec/DOSSIER.md` § 4 | `crates/vq-p0`, `crates/phy` |
| Ce qui est gelé, ce qui est expérimental | `docs/adr/0014-statut-experimental-identifiants-normatif.md` | |
| Vers où va la spécification | `docs/adr/0016-esquisse-du-manifeste-v2.md`, `docs/adr/0017-principe-general-de-normalisation.md` | |

## Vérifier votre implémentation

Commencez par le transport. `docs/spec/fixtures/v1.json` contient des valeurs de CRC32C, la parité et les
syndromes Reed-Solomon, un manifeste avec son `manifest_id` et son étiquette, le fichier vide, des
paquets V1, des preuves de Merkle sur trois chunks et des états de Haar P0. Votre code doit
produire les mêmes octets. Le programme qui a écrit le fichier le revérifie :

```sh
python docs/spec/reference_vectors.py --check
python docs/spec/research_vectors.py --check
python docs/spec/v3_vectors.py --check
python tools/sim/p0_reference.py --check
```

Le 2026-12-16, les quatre ont affiché `PASS`. `docs/spec/research_vectors.py` importe
`docs/spec/reference_vectors.py`, rangé dans le même dossier : ne le lancez pas avec `python -I`. `docs/spec/v3_vectors.py` et le fichier de
recherche couvrent des formats de laboratoire qui ne circulent pas sur le fil.
`p0_reference.py` rend le canvas P0 d'après la spécification et vérifie qu'OpenCV y trouve ses
quatre marqueurs.

Le moteur Rust est éprouvé contre les mêmes vecteurs et contre ses propres sorties figées :

```sh
cargo test -p vq-wire --test fixtures
cargo test -p vq-content --test fixtures
cargo test -p vq-phy --test oracle_p0
cargo test -p vq-fountain --test conformance
cargo test -p vq-fast --test ff1_golden
cargo test -p vq-softfec --test lab_conformance --test int_vectors
```

Tous ont réussi le 2026-12-16. Tous ne sont pas indépendants. `ff1_golden` compare des images FF1
à des empreintes produites par le moteur lui-même : il voit un changement, pas une mauvaise
lecture du format. Les vecteurs LDPC viennent du code de laboratoire du même projet, et les
matrices ne sont pas encore publiées comme données. Il n'existe aucun vecteur indépendant pour
RaptorQ : `vq-fountain` vérifie ce qui peut l'être sans (table K' de la RFC 6330, caractère
systématique, linéarité).

Pour une chaîne entière, les exemples Rust de [rust.md](rust.md) envoient un fichier et le
reconstruisent. Donnez à votre récepteur les images PGM qu'écrit `send_states`, ou donnez à
`receive_states` les images que dessine votre émetteur :

```sh
cargo run -p vorqalux-tx --example send_states -- fichier.bin target/vq-demo/images
cargo run -p vorqalux-rx --example receive_states -- target/vq-demo/images target/vq-demo/reception
```

## Sur quoi compter

| | Statut |
|---|---|
| Chunk de 262 144 octets, manifeste V1 de 256 octets, CRC32C, SHA-256 du fichier, arbre de Merkle des chunks | provisoire, candidat à la voie normative |
| Identifiants de FF1 et P0, comme la version `0xF1` du bandeau | gelés, pour que les anciens enregistrements restent rejouables |
| FF1, FF1-H et P0 comme formats | expérimentaux ; un récepteur futur peut les abandonner |
| Codes LDPC 0 à 3 | décidés pour FF1 ; les codes 4 à 6 sont expérimentaux |
| Code fontaine | RaptorQ est la seule famille implémentée ; le manifeste nomme la famille (valeur 1), d'autres peuvent venir |
| Champ inconnu | aujourd'hui, tout ce qui est inconnu est refusé ; les règles d'extension ne sont pas écrites |

Deux implémentations d'accord sur les vecteurs d'aujourd'hui peuvent diverger quand la
spécification 1.0 changera quelque chose. Gardez la version du format visible dans votre code et
dans ce qu'il produit.

## Quand votre code et les vecteurs divergent

Ne partez pas du principe que les vecteurs ont raison. Les oracles ont été écrits à part du code
Rust justement pour qu'un désaccord montre lequel des deux a mal lu les documents de conception.
Là où les documents laissaient un choix ouvert, l'oracle dit quelle lecture il a retenue (voir le
début de `tools/sim/p0_reference.py`). Relisez la section suivie, puis le vecteur.
