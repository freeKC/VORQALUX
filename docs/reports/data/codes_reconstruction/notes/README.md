# Notes de lecture de l'étude comparée des familles de reconstruction

Notes de lecture du rapport `docs/reports/CODES_reconstruction_etude.md` (lot ETU-1, arbitrage § 6,
ligne de backlog `REC-CODES-01`). Une note par source ou par groupe de sources voisines. Toutes les
pages ont été lues le **2026-12-06**. Les citations sont courtes et gardées dans leur anglais
d'origine, guillemets droits ; ce que la lecture n'a pas pu établir est marqué **NON VÉRIFIÉ**.

Méthode : pages publiques lues en texte ; requêtes faites de termes techniques (noms de codes,
numéros de RFC, noms de bibliothèques publiques) ; aucune donnée du dépôt, aucun nom du projet, de
ses membres ou de leurs comptes dans une requête ni dans une adresse. Écart à signaler : trois
recherches bibliographiques contenaient en plus le nom d'auteurs d'articles publics de la
littérature (articles sur les codes fontaines, les codes produits et le codage creux), pour
retrouver leurs références ; aucune ne concernait une personne liée au projet. Cet écart à la règle
(aucun nom de personne dans une requête, sans exception pour les auteurs publics) est signalé au
propriétaire ; il n'est pas réparable après coup. Depuis, aucune recherche nominative : les
références se cherchent par titre, DOI ou numéro arXiv, ou par termes techniques seulement (c'est le
cas de la recherche de la note c13). Une recherche a aussi contenu le nom de l'éditeur d'une
bibliothèque (déjà signalé dans le rapport, § 9). Les PDF n'ont pas
pu être lus (aucun outil d'extraction de texte disponible ce jour) : seules leurs pages de résumé
l'ont été. Une encyclopédie en ligne est une **source secondaire** ;
elle est citée comme telle, avec la date de la révision lue, et ne remplace pas l'article fondateur.

**Ce dossier ne traite pas de propriété intellectuelle.** La situation des brevets et des
déclarations est l'objet de `docs/reports/PI_codes_de_reconstruction.md` et de ses notes
(`docs/reports/data/pi_codes/`), auxquels l'étude renvoie sans rien refaire ni conclure de
juridique. Une licence de logiciel citée ici est une licence **déclarée** par la page lue ; elle ne
dit rien des brevets (arbitrage § 6).

| Note | Source | Lue |
|---|---|---|
| `c01_rfc6330.md` | RFC 6330 (RaptorQ), texte de l'éditeur des RFC | oui |
| `c02_rfc5053.md` | RFC 5053 (Raptor), texte de l'éditeur des RFC | oui, 100 000 premiers caractères |
| `c03_rfc5510.md` | RFC 5510 (Reed-Solomon pour objets) | oui |
| `c04_rfc5170.md` | RFC 5170 (LDPC Staircase et Triangle) | oui |
| `c05_rfc8681.md` | RFC 8681 (RLC à fenêtre glissante) | oui |
| `c06_lt_soliton.md` | Codes LT et distribution de soliton (encyclopédie, source secondaire) ; article fondateur et synthèses | encyclopédie oui ; articles **non** |
| `c07_raptor_online.md` | Codes Raptor et codes en ligne (encyclopédie, source secondaire) | oui ; articles fondateurs **non** |
| `c08_rlnc_creux.md` | RLNC creux : résumé d'un article public ; références relevées par recherche | résumé oui ; articles **non** |
| `c09_lrc.md` | Codes à réparation locale : résumé d'un article de conférence ; encyclopédie | oui (résumé et encyclopédie) |
| `c10_codes_produits.md` | Codes produits : références relevées par recherche ; résumé d'un article public | résumé oui ; article fondateur **non** |
| `c11_implementations.md` | Bibliothèques publiques : registre crates.io (API), dépôts publics | oui, sauf deux (voir la note) |
| `c12_synthese_primer.md` | Synthèse publique sur les codes fontaines (arXiv 1305.0918) | page de résumé oui ; PDF **non lu** |
| `c13_ldpc_fenetre.md` | Codes LDPC à couplage spatial, décodage par fenêtre : résumé d'un article public (arXiv 1106.0075) | page de résumé oui ; article **non lu** |
