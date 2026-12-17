# ADR 0007 : Persistance bornée des fragments V1 et identité de version par SHA-256 tronqué

Date : 2026-12-02 ; Statut : accepté

## Contexte

En P0, un symbole RaptorQ de 256 octets voyage en 8 fragments V1 de 32 octets (DOSSIER §5) ; il
faut les 8 pour livrer le symbole. DOSSIER §8 prévoit un « journal fragments/symboles
append-only », de ne « jamais évincer silencieusement des fragments utiles sans compteur », et un
plafond de 1,5·S + 64 Mio de données temporaires. DOSSIER §5 impose : identité de fragment =
(tag, type, bloc, ESI, fragment) ; toute copie du même fragment doit être identique ; en cas de
conflit, quarantaine et attente de répétition, jamais « premier arrivé gagne ».

Deux constats ont guidé la décision :
- sans persistance, le LRU d'assemblage borné évince les symboles incomplets entre deux visites
  d'un bloc ; la campagne T08 (`research/reports/M2_synthetic.md` §T08, `research/reports/T08_logical.md`)
  attribue le coût dominant à la fragmentation combinée à cette éviction (compteur
  `fragments_evicted`) ;
- CRC32C est affine : un faux de même CRC se construit sans calcul coûteux
  (`crates/rx/tests/adversarial.rs::crc_kernel_delta_collides`). Le CRC ne peut donc pas servir à
  distinguer deux versions d'un même (bloc, ESI).

## Décision

### Persistance bornée (`crates/rx/src/session.rs`, `assembly.rs`, `store.rs`)

- `Limits::persist_fragments` (vrai par défaut) : à l'éviction d'un symbole **source** (ESI < K)
  incomplet du LRU d'assemblage, ou avant fermeture, ses fragments non encore persistés sont écrits
  dans le segment du bloc (enregistrement de 268 octets, masque de fragments m ≠ 0, voir
  ADR 0003). À la visite suivante du bloc ou après redémarrage, ils amorcent un nouvel assemblage
  (`Restored`) et restent soumis à la détection des conflits.
- Les fragments de **réparation** (ESI ≥ K) ne sont pas persistés : leur ESI change à chaque
  visite (DOSSIER §7.1), un fragment de réparation partiel ne sera pas complété avant le retour
  de la voie à e = 0 (ou une réémission par un autre émetteur ou une reprise de l'émetteur), ce
  qui est trop tard pour un LRU borné. Leur perte est comptée (`fragments_evicted`).
- Bornes :
  - par bloc, au plus 4·K enregistrements de fragments (`FRAG_RECORDS_PER_K = 4`, environ 1,1 Mio
    par bloc d'après le commentaire du code) ;
  - au total, au plus un quart du plafond temporaire (`FRAG_CAP_DIVISOR = 4`) : les symboles
    complets restent prioritaires ;
  - et jamais au-delà du plafond temporaire global.
  Tout refus est compté (`fragments_refused_cap`) ; rien n'est jeté sans compteur.
- Pas de persistance pour un bloc VERIFIED, une session en erreur ou finalisée.

### Identité de version (`crates/rx/src/store.rs::fingerprint`)

- L'**adresse** d'un symbole reste (manifest_id, bloc, ESI) et celle d'un fragment
  (tag, type implicite, bloc, ESI, fragment) : voie, tuile, horodatage n'y participent pas.
- La **version** (le contenu) d'un symbole est identifiée par les **64 premiers bits du SHA-256**
  de ses 256 octets (`Fingerprint = [u8; 8]`), recalculés à la relecture du disque ; jamais par le
  CRC. Elle sert à la déduplication et à l'arbitrage des conflits.
- Arbitrage : une version n'est utilisée que si elle est unique, ou majoritaire avec
  `conflict_lead` = 2 votes d'avance ; au plus 4 versions par (bloc, ESI)
  (`MAX_SYMBOL_VERSIONS`) et 3 versions concurrentes par fragment (`MAX_ALT_VERSIONS`).
- L'empreinte **n'est pas une preuve** : seule la preuve Merkle du record décodé décide qu'un
  chunk est VERIFIED (ADR 0003, `vq-content::verify_record`).

## Alternatives examinées

| Option | Raison du choix ou du rejet |
|---|---|
| Ne rien persister (comportement initial) | Conservé derrière `persist_fragments = false` ; reproduit l'éviction observée dans la simulation logique T08 (`research/reports/T08_logical.md`). |
| Persister aussi les fragments de réparation | Rejeté : ils ne peuvent pas être complétés (ESI non répété avant le retour à e = 0). |
| Identité de version par CRC32C | Rejeté : CRC affine, collision constructible (`crc_kernel_delta_collides`). |
| SHA-256 complet (32 octets) | Non retenu : 8 octets suffisent pour départager les versions d'une même adresse (au plus 4) ; la sécurité repose sur Merkle, pas sur l'empreinte. Coût mémoire de la déduplication : 12 octets par symbole suivi (ESI + empreinte). |
| Hachage non cryptographique rapide (xxHash…) | NON ÉVALUÉ : `sha2` est déjà une dépendance ; aucune mesure comparative. |

## Écarts au DOSSIER

- DOSSIER §8 parle d'un journal de fragments sans distinction : ici seuls les fragments des
  symboles sources sont journalisés.
- Le plafond par bloc (4·K enregistrements) et la part de 1/4 du plafond temporaire sont des
  choix de cet ADR, non chiffrés dans le DOSSIER.
- L'empreinte tronquée à 64 bits n'est pas mentionnée par le DOSSIER ; elle ne change pas
  l'identité normative d'un fragment, seulement la comparaison de contenus.

## Preuves

- `crates/rx/tests/fragments.rs` : `partial_sources_survive_eviction_and_complete_on_revisit`,
  `persisted_fragments_survive_restart`, `conflict_with_persisted_fragment_is_detected`,
  `repair_fragments_are_not_persisted_and_are_counted_lost`,
  `disabled_persistence_keeps_previous_behaviour`, `fragment_records_are_bounded_by_the_temp_cap`.
- `crates/rx/tests/adversarial.rs` : `fragment_conflict_is_quarantined_until_majority`,
  `symbol_conflict_waits_for_repetition`, `crc_kernel_delta_collides`,
  `crc_colliding_forgery_is_a_conflict_not_a_duplicate`,
  `corrupted_source_with_valid_crc_is_rejected_by_merkle_and_recovered`.
- Exécution : `cargo test --locked --workspace --exclude vorqalux-tx --no-fail-fast` le
  2026-12-02 (401 réussis, 0 échec, 12 ignorés) inclut ces tests.

## Conséquences

- L'usage disque sous fortes pertes augmente (fragments persistés), dans les bornes ci-dessus.
- La campagne T08 (`research/reports/T08_logical.md`, l. 48 : fragments incomplets gardés seulement
  dans le LRU d'assemblage) décrit le comportement **antérieur** à cette persistance ; elle n'a
  pas été rejouée pour cet ADR ; ses chiffres ne doivent pas être attribués à la configuration
  actuelle sans nouvelle exécution.
- Une collision d'empreinte 64 bits entre deux versions d'une même adresse ferait traiter un faux
  comme un doublon de la version vraie (ou l'inverse). Conséquence attendue, **non testée** : échec
  de la preuve Merkle du bloc, quarantaine et nouvelles tentatives, éventuellement blocage de cet
  ESI ; jamais un fichier publié faux, car Merkle et le SHA-256 final restent obligatoires.
