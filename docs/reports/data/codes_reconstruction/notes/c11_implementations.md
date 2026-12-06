# c11 : implémentations publiques et licences déclarées

Lues le 2026-12-06. Une licence de logiciel déclarée ne dit rien des brevets (arbitrage § 6 ;
`docs/reports/PI_codes_de_reconstruction.md` § 4.4). Aucune de ces bibliothèques n'a été compilée,
exécutée ni auditée (NOT RUN).

| Bibliothèque | Famille | Langage | Licence déclarée | Source lue | Remarques relevées |
|---|---|---|---|---|---|
| `raptorq` | RaptorQ (RFC 6330) | Rust | Apache-2.0 (version 2.0.2) | https://crates.io/api/v1/crates/raptorq | dernière version 2.0.2 ; celle du projet (`crates/fountain/Cargo.toml` l. 13) ; source déjà lue : `docs/reports/data/pi_codes/n13_crate_raptorq.md` |
| OpenRQ | RaptorQ (RFC 6330) | Java (déduit, non déclaré par la page) | Apache-2.0 | https://github.com/openrq-team/OpenRQ | « follows exactly the instructions of RFC 6330 (RaptorQ) » ; un seul sous-bloc par bloc source ; « Not being actively developed any more » |
| Wirehair | fontaine propre (ni RFC 5053 ni RFC 6330) | C, C++ | BSD-3-Clause | https://github.com/catid/wirehair | « O(N) Fountain Code for Large Data » ; « On average it takes about N + 0.02 packets to recover » ; « not an ideal MDS code » ; « supported maximum K=64,000 » ; rappelle que le récepteur doit vérifier le résultat par une empreinte de confiance |
| Leopard-RS | Reed-Solomon MDS, GF(2^8) et GF(2^16) | C, C++ | BSD-3-Clause | https://github.com/catid/leopard | « O(N log N) » (ligne de présentation seulement) ; bornes incohérentes dans la page (65 535 ou `K + R <= 65536`) |
| `reed-solomon-simd` | Reed-Solomon GF(2^16) | Rust | « MIT AND BSD-3-Clause » (version 3.1.0) | https://crates.io/api/v1/crates/reed-solomon-simd et https://static.crates.io/readmes/reed-solomon-simd/reed-solomon-simd-3.1.0.html (fiche de la version 3.1.0 servie par le registre) | « O(n log n) complexity » ; « Any combination of 1 - 32768 original shards with 1 - 32768 recovery shards » ; « Up to 65535 original or recovery shards is also possible with following limitations » ; « Shard size must be even » ; « based on Leopard-RS » (fiche du registre, relue le 2026-12-06) |
| `reed-solomon-erasure` | Reed-Solomon | Rust | MIT (version 6.0.0) | https://crates.io/api/v1/crates/reed-solomon-erasure | dernière mise à jour du registre : 2022-09-23 |
| Kodo | RLNC (dense, systématique, creux, « perpetual », fenêtre glissante) | C++ | **NON VÉRIFIÉE** : selon des résultats de recherche (présentations publiques de 2013, article ACM), source disponible sous licence gratuite pour la recherche et l'enseignement, payante pour un usage commercial | documentation de l'éditeur : connexion refusée le 2026-12-06 ; dépôt public essayé : HTTP 404 | ne pas tenir pour une bibliothèque à source ouverte au sens OSI avant lecture des termes |
| OpenFEC | Reed-Solomon, LDPC Staircase, autres | C | **NON VÉRIFIÉE** | le domaine du projet redirige le 2026-12-06 vers une page de vente de nom de domaine | état et licence à rechercher ailleurs |

## Adresses et noms de comptes

Les adresses des dépôts publics de Wirehair, de Leopard-RS et d'OpenRQ contiennent le nom du compte
tiers qui les héberge. La règle de citation (adresse de chaque source lue) et la règle d'hygiène des
fichiers (aucun nom de compte) se contredisent ici. Pour `reed-solomon-simd`, la fiche du registre
suffit et l'adresse du dépôt a été retirée. Pour les trois autres, aucune autre source n'a été lue :
l'adresse est gardée, et le choix (garder, retirer, ou remplacer par une archive publique) est laissé
au propriétaire (rapport § 8).

## NON VÉRIFIÉ

- Interopérabilité de `raptorq` avec OpenRQ ou une autre implémentation : jamais vérifiée par le
  dépôt (`IND-I5-05`, `crates/fountain/tests/conformance.rs` l. 3-4 : « ne livre aucun vecteur de
  référence public »).
- Performances annoncées par Wirehair et Leopard-RS : chiffres des auteurs, sur leur matériel.
- Bibliothèque publique de RLNC creux à source ouverte (OSI) : aucune identifiée ce jour.
- Bibliothèque publique de codes à réparation locale ou de codes produits pour effacements : aucune
  identifiée ce jour.
