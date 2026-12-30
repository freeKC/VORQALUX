# Modèle de menace de VORQALUX

Date : 2026-12-28. Ligne de backlog : `IND-I5-04`. Document interne, en français, tiré du code à cette
date ; chaque protection citée renvoie à du code et, quand il y en a un, à un essai. Une première
campagne de fuzzing guidée par la couverture a eu lieu le 2026-12-28, 30 minutes par cible
([rapport](../../research/reports/FUZZING_campagne_2026-12-28.md)) : aucun défaut du produit trouvé ; ses
limites sont dites dans le rapport. Les cibles sont décrites dans [`fuzz/README.md`](../../fuzz/README.md).

## 1. Ce que le produit garantit, et ce qu'il ne garantit pas

VORQALUX affiche un fichier sur un écran, une caméra le lit. Il n'y a ni voie de retour, ni réseau, ni
compte.

| Propriété | État |
|---|---|
| Intégrité | Un fichier n'est publié que si son SHA-256 est celui du **manifeste reçu** (`crates/rx/src/session.rs`, `finalize` ; essais `wrong_file_sha_is_never_published` et `lying_merkle_root_never_produces_a_final_file` de `crates/rx/tests/adversarial.rs`). Cela protège des erreurs de lecture et d'un second écran, pas d'un émetteur malveillant : le manifeste vient de lui. |
| Authenticité | **Aucune.** Rien n'identifie l'émetteur. Un hôte qui connaît d'avance le SHA-256 attendu peut l'exiger (`VQRX_CONSENT_EXPECTED_SHA256`, `expect_sha256`) ; c'est le seul lien possible avec une source connue. |
| Secret du contenu | **Aucun.** Rien n'est rendu illisible : toute caméra qui voit l'écran peut recevoir le fichier. Un film de l'écran peut être décodé plus tard. |
| Disponibilité | Non garantie : un tiers qui montre un écran dans le champ peut retarder ou empêcher une réception (§ 5). |

## 2. Acteurs

| Acteur | Ce qu'il maîtrise | Ce qu'il cherche |
|---|---|---|
| Émetteur hostile | tout ce qui est décodé d'une image : bandeau, blocs, manifeste, symboles, nom et contenu du fichier | faire planter ou bloquer le récepteur, épuiser sa mémoire ou son disque, écrire hors du dossier prévu, faire ouvrir un fichier ou un lien |
| Écran tiers dans le champ | la même chose, en même temps qu'un émetteur légitime dont il voit l'étiquette | remplacer ou abîmer le fichier en cours, faire accepter le sien |
| Auteur du fichier reçu | les octets du fichier, justes au sens du SHA-256 | attaquer l'application qui l'ouvrira |
| Auteur d'un lien reçu | une adresse `http` ou `https` | tromper la personne sur le site ouvert |
| Autre programme, ou autre utilisateur, de l'appareil récepteur | le dossier de travail du récepteur, si les droits du système le permettent | modifier une session persistée, un fichier déjà publié |
| Intégrateur du SDK | la configuration, les tampons d'images, le dossier, l'accord donné | rien d'hostile, mais une erreur de sa part ne doit pas devenir une corruption de mémoire |

## 3. Surfaces d'entrée

« Cible » : fonction de `fuzz/cibles/src/`, essayée sur ses graines et sur des mutations
pseudo-aléatoires (`fuzz/cibles/tests/essais.rs`).

| Surface | Où | Vient de | Cible |
|---|---|---|---|
| Image de caméra : détection des marqueurs, amorçage, règles, démodulation FF1 | `crates/phy/src/detect.rs`, `crates/fast/src/ff1/`, `crates/fast/src/front.rs` | écran | `image_ff1`, `image_brute` |
| Image de caméra, profil P0 | `crates/phy/src/demod.rs` | écran | `image_p0`, `image_brute` |
| Description d'une image (dimensions, pas, recadrage) | `crates/vq-frame/src/lib.rs`, `crates/vorqalux-rx/src/runtime/frame.rs` | hôte | `geometrie_image` |
| Image MJPEG d'une webcam, sous Linux | `apps/webcam-rx/src/mjpeg.rs`, `apps/webcam-rx/src/mjpeg_linux.rs` | périphérique | `mjpeg` |
| Bandeau FF1 (20 octets) et géométrie qui s'en déduit ; en-tête du profil universel candidat, lu par aucun récepteur à ce jour | `crates/vq-ff1/src/banner.rs`, `crates/vq-ff1/src/geometry.rs`, `crates/vq-ff1/src/universal/header.rs` | écran | `bandeau_ff1` |
| Bloc LDPC, charge d'un bloc | `crates/softfec/src/block.rs`, `crates/vq-ff1/src/packet.rs` | écran | `bloc_ldpc`, `bloc_ff1` |
| Paquets V1, V2, E3 et code de Reed-Solomon | `crates/wire/src/` | écran | `paquet_v1`, `paquet_v2`, `paquet_e3`, `reed_solomon` |
| Manifeste V1, nom du fichier | `crates/wire/src/manifest.rs`, `crates/content/src/name.rs` | écran | `manifeste`, `nom_fichier` |
| Symboles et code fontaine (RaptorQ) | `crates/fountain/src/decoder.rs`, `crates/rx/src/decode.rs` | écran | `fontaine` |
| Preuve de Merkle | `crates/content/src/merkle.rs` | écran | `merkle` |
| Récepteur persistant, ingestion FF1, petits contenus (ADR 0022) | `crates/rx/src/receiver.rs`, `crates/rx/src/ff1.rs`, `crates/rx/src/short.rs` | écran | `recepteur_v1`, `ingestion_ff1` |
| Sens d'un fichier livré : fichier, texte ou lien (ADR 0019) | `crates/rx/src/delivered.rs` | écran | `contenu_livre` |
| Session persistée : manifeste, journal, segments, `file.part` | `crates/rx/src/session.rs`, `crates/rx/src/commits.rs`, `crates/rx/src/store.rs` | disque | `reprise_session` |
| État d'émission sauvé | `crates/sched/src/fast.rs`, `crates/sched/src/policy.rs` | disque | `etat_emetteur` |
| Configuration JSON, interface C (réglages d'une source, état de l'appareil et métadonnées d'une image compris, ABI 3.4) | `crates/vorqalux-rx/src/runtime/config.rs`, `crates/vorqalux-rx/src/runtime/fast/config.rs`, `crates/capi/rx/src/` | hôte | `config_json`, `interface_c` |
| Programme de types | `crates/vq-ff1/src/program.rs` | hôte (émission) | `programme_ff1` |
| Catalogue D1, jeux de captures | `crates/content/src/d1.rs`, `crates/vq-replay/src/capture.rs` | outils | `catalogue_d1`, `jeu_de_captures` |

La trace de diagnostic (`vqrx_start_trace`, ABI 3.4) écrit là où l'hôte le dit, et là seulement : elle remplace
le fichier désigné quel qu'il soit et suit un lien symbolique. Une application ne doit donc pas y passer un
chemin venu d'ailleurs, ni un dossier où un autre programme peut poser un lien. Elle contient le nom, la
taille, le SHA-256 et le chemin du fichier reçu, aucun de ses octets
(`a_rough_reception_still_works_and_its_trace_holds_no_file_byte`, `crates/capi/rx/src/tests_abi34.rs`). Le
SHA-256 d'un très petit contenu suffit pourtant à le retrouver par essais : un code à six chiffres dans un
texte connu, en quelques secondes. Une trace, un instantané ou un bilan se traitent donc comme le contenu
lui-même. Sa taille est bornée, 128 Mio par défaut, hors de `disk_budget`. Sans cet appel, rien n'est écrit. Elle n'a pas de
cible : son entrée est ce chemin. L'ancien pont Android (`crates/ffi`) écrit la même trace sans borne.

Sans cible : le pipeline à fils `crates/fast/src/ff1/realtime.rs` et la session rapide
(`crates/vorqalux-rx/src/runtime/fast/`), qui enchaînent les mêmes étages ; le collecteur multi-sources
(`crates/rx/src/multi.rs`) ; l'égaliseur à voisinage, coupé par défaut ; les liaisons JNI
(`crates/ffi`, `crates/capi/rx/src/jni_sdk.rs`) ; le module WebAssembly de réception (`crates/web-rx`,
prototype) ; le code Kotlin, Swift et JavaScript des applications ; l'accès aux webcams (Media
Foundation, V4L2). Le format d'essai `vqframes` n'est lu que par un exemple C et par des essais :
l'exemple borne les dimensions à 16 384 avant d'allouer (`crates/capi/examples/vqrx_recevoir.c`).

## 4. Protections en place

### 4.1 Contre un émetteur hostile

| Menace | Protection | Preuve |
|---|---|---|
| Allocation dimensionnée par un bandeau | réglages contrôlés avant toute allocation : écran d'au plus 8 192 pixels de côté, 4 Mi cellules au plus, listes fermées de cellules et de codes (`Ff1Format::validate_in`) | `hostile_formats_are_refused_before_allocation` (`crates/vq-ff1/src/geometry.rs`) |
| Accumulation d'états, de géométries ou de types forgés | 4 états ouverts, 8 observations par état, 6 géométries par session, permutations bornées | `frozen_screen_is_bounded`, `forged_alternation_of_two_mixed_sessions_is_bounded`, `forged_type_flood_and_period_flapping_in_one_tag_are_bounded` (`crates/fast/tests/ff1_hostile.rs`) |
| Fichier annoncé démesuré | manifeste refusé au-delà de `Limits::max_file_size` (100 Gio par défaut), avant toute allocation ; budget disque contrôlé à l'accord s'il est donné ; même borne à la reprise depuis le 2026-12-28 | `excessive_size_is_refused_before_any_allocation`, `persisted_session_beyond_the_size_limit_is_not_resumed` (`crates/rx/tests/adversarial.rs`) |
| Symboles sans fin | tampon d'avant accord borné en taille et en âge, assemblage et suivi en LRU, nombre de symboles par bloc plafonné, données temporaires plafonnées | `ram_stays_bounded_with_many_partial_blocks`, `assembly_and_prebuffer_are_bounded_and_counted`, `disk_cap_reclaims_dead_records_then_reports_low_storage` (`crates/rx/tests/bounds.rs`) |
| Calcul sans fin | 12 décodages au plus par tentative, puis quarantaine et purge ; 180 essais au plus de la voie courte entre deux purges | `quarantine_then_recovery_with_more_symbols` (`crates/rx/tests/adversarial.rs`), `crates/rx/tests/petits_contenus_hostiles.rs` |
| Symbole faux au CRC juste | version identifiée par SHA-256 tronqué et non par CRC, vote entre versions, preuve de Merkle avant toute écriture dans le fichier | `crc_colliding_forgery_is_a_conflict_not_a_duplicate`, `corrupted_source_with_valid_crc_is_rejected_by_merkle_and_recovered` |
| Panique de la bibliothèque RaptorQ | rattrapée et comptée (`run_job_guarded`, `crates/rx/src/decode.rs`) ; aucune observée. Un module WebAssembly ne peut pas la rattraper | cibles : `decode_panics` doit rester nul |
| Écriture hors du dossier, nom trompeur | le nom reçu n'est jamais un chemin : séparateurs, caractères de contrôle, invisibles et de sens d'écriture retirés, noms de périphériques de Windows préfixés, 128 octets au plus ; le dossier de session porte le SHA-256 du manifeste | `crates/content/tests/sanitize.rs`, `hostile_name_stays_inside_session_directory` |
| Écriture sans accord | rien n'est écrit sur le disque avant l'accord (`Receiver::confirm`), sauf dans une session déjà acceptée que son émission reprend (§ 5, point 10) ; les parcours « Recevoir » posent la question (`ASK_CONFIG` de `apps/desktop/src/recv.rs`, `ConsentGate` d'Android et d'iOS) | `excessive_size_is_refused_before_any_allocation` (aucune session créée) ; `anything_else_is_still_asked`, `an_unanswered_offer_is_never_resumed` (`crates/capi/rx/src/tests_abi35.rs`) |
| Lien ou texte trompeur | jamais ouvert sans geste ; `http` et `https` seulement, sans partie utilisateur, ASCII, hôte montré seul, adresse revalidée juste avant l'ouverture ; caractères cachés rendus visibles | `crates/rx/tests/contenu_livre.rs`, `only_revalidated_web_addresses_reach_shell_execute` (`apps/desktop/src/received.rs`) |
| Corruption de mémoire | code non sûr interdit dans les crates qui lisent les octets de l'écran (`forbid(unsafe_code)`) ; le JPEG est décodé en Rust sans code non sûr sous Linux | attributs des crates ; en-tête de `apps/webcam-rx/src/mjpeg_linux.rs` |

### 4.2 Contre un écran tiers

L'étiquette d'une session est faite des 64 premiers bits du SHA-256 de son manifeste. Un autre fichier
a une autre étiquette : ses symboles ne se mêlent pas à la session en cours, et son manifeste ne
remplace pas la session active (`OtherSessionActive`). Deux manifestes différents de même étiquette
suspendent les sessions (`simulated_tag_collision_suspends_sessions`, `crates/rx/src/tests.rs`). Une
image à cheval sur deux sessions ne crée pas d'état fantôme
(`straddling_frame_between_sessions_creates_no_phantom_state`, `crates/fast/tests/ff1_hostile.rs`).

L'étiquette est publique : un tiers peut émettre des symboles faux sous l'étiquette légitime. Ils sont
rejetés par la preuve de Merkle, au prix de temps et de calcul (§ 5).

### 4.3 Contre le stockage local

Le dossier de travail n'est pas une frontière : qui peut y écrire peut supprimer une session, ou en déposer
une, que la reprise automatique prend pour un contenu accepté (§ 5, point 10). Le
récepteur s'engage seulement à ne pas publier un fichier faux : manifeste relu contre le nom de son
dossier, journal et segments protégés par CRC32C, SHA-256 complet avant publication
(`garbage_in_persisted_files_never_panics`, `crates/rx/tests/robustness.rs` ;
`final_sha_mismatch_reverifies_and_revokes_bad_chunk`, `crates/rx/tests/resume.rs`). Une suppression de
session reconstruit le nom du dossier à partir de 32 octets, jamais d'un chemin donné
(`delete_session`, `crates/vorqalux-rx/src/runtime/store.rs`).

### 4.4 Contre une erreur d'intégration

Pointeurs, longueurs, `struct_size` et UTF-8 contrôlés avant toute lecture (`crates/capi/common/src/lib.rs`) ;
panique arrêtée à la frontière ; poignées marquées, jamais réutilisées. Le consentement et les budgets
ne peuvent pas être changés par la configuration avancée
(`consent_and_budgets_are_written_by_the_library_only`, `crates/capi/rx/src/receiver.rs` ; cible
`config_json`). Un pointeur non nul mais faux reste hors d'atteinte de ces contrôles.

### 4.5 Réseau

Aucune crate de réseau dans l'arbre des dépendances, aucun `std::net` dans les sources, aucune
permission réseau sous Android (`apps/cli/tests/t06_no_network.rs`). L'ouverture d'un lien reçu passe
la main au navigateur, qui, lui, contacte le site.

## 5. Risques restants

1. **Le fichier reçu peut être hostile** pour l'application qui l'ouvre. VORQALUX ne l'analyse pas. Sous
   Windows, il ne lui pose pas de marque d'origine (`Zone.Identifier`) : le système n'avertit donc pas à
   l'ouverture comme pour un téléchargement (constat de l'ADR 0020, non traité).
2. **Aucune identité de l'émetteur** : la question « Recevoir ce fichier ? » ne peut montrer que le nom
   et la taille, choisis par l'émetteur. Dans une foule d'écrans, la personne peut accepter le mauvais.
3. **Lecture par un tiers** : toute caméra dans le champ reçoit le même fichier.
4. **Déni de service optique** : bandeaux forgés, symboles faux sous l'étiquette légitime, états abandonnés
   par un changement d'époque. Mémoire et essais sont bornés, la durée de réception ne l'est pas. Le coût
   de calcul se multiplie : des règles et des bandeaux retouchés font clore plusieurs états fantômes en
   une image, et chacun coûte un décodage LDPC mené au bout (50 itérations ; 20 en temps réel quand des
   états attendent, `ldpc_capped_iterations`). Vu par la cible `image_ff1` : cinq états clos par une image.
5. **Outils experts et ligne de commande** (`BASE_CONFIG` de `apps/webcam-rx/src/rx.rs`) : ils acceptent le premier manifeste valide par défaut
   (`accept` à `first`), sans question. À ne pas employer devant un écran inconnu.
6. **Fichier déjà publié puis modifié sur le disque** : seule sa taille est revue par le cœur à la reprise
   d'une session finie (`finalize`).
7. **Code tiers sur le chemin hostile** : `raptorq`, `serde_json`, `sha2`, `unicode-normalization`,
   `zune-jpeg` sous Linux, et les décodeurs vidéo du système. Versions épinglées ; pas de veille des
   vulnérabilités automatisée dans le dépôt.
8. **Surfaces sans cible** du § 3 ; campagne guidée par la couverture courte (30 minutes par cible, une
   fois) et taux de couverture du code non mesuré
   ([rapport](../../research/reports/FUZZING_campagne_2026-12-28.md)).
9. **Lien** : un domaine trompeur mais bien formé (`banque.example.autre.example`) n'est pas signalé
   (limite écrite de l'ADR 0019).
10. **Reprise sans nouvel accord** : dans l'application Android, le SDK Kotlin (défaut depuis le 2026-12-30) et
   l'interface C si l'hôte le demande (`VQRX_CONSENT_MANUAL_AUTO_RESUME`), un contenu déjà accepté reprend dès
   que son manifeste est revu, sans question et sans limite de durée. Dans le SDK et l'interface C, seulement
   s'il est le premier vu par la réception : dès qu'un autre, même nouveau, a été offert ou reçu, il est offert, et
   sans réponse il n'est pas reçu. Ne pas répondre n'efface pas l'accord d'autrefois : à la réception suivante, il reprend, tant que la
   session n'est pas supprimée. Le manifeste est public : un tiers qui l'a filmé peut le réémettre et faire
   reprendre l'écriture, à l'insu de la personne si l'application ne montre pas la réception en cours ; réémettre
   celui d'un contenu déjà publié le fait annoncer reçu aussitôt, sans aucune donnée. Il ne peut faire publier que
   le fichier accepté, SHA-256 compris ; il peut consommer du calcul et de la place au-delà du budget disque, et
   occuper le récepteur : l'autre contenu attend alors une offre. Une session posée dans le magasin par un autre
   programme vaut accord. Parades : magasin dans le stockage privé, réception montrée à l'écran, session supprimée
   après usage, ou `askBeforeResume`

## 6. Sûreté des personnes

Le signal fait alterner vite des zones claires et sombres. Le risque pour les personnes photosensibles
est déjà documenté (`docs/product/DOCUMENTATION_PLAN.md` § 2.3,
`research/reports/CONFORT_VISUEL_analyse.md`) : la conformité des signaux au critère WCAG 2.3.1 y est
« non vérifiée ». Les applications et le composant Web montrent un avertissement avant l'émission
(`apps/desktop/src/consent.rs`, `web/sender/vorqalux-sender.js`). Un émetteur hostile n'est tenu à rien
de tout cela. Ce document n'ajoute aucune conclusion.

## 7. Hors champ

Appareil déjà compromis (système, compte de l'utilisateur, pilote de caméra) ; chaîne de construction,
comptes de publication et signature des binaires ; canaux auxiliaires (consommation, durée) ; brouillage
lumineux de la caméra ; contenu légal ou non des fichiers échangés.

## 8. Tenir ce document à jour

Une surface nouvelle s'ajoute au § 3 avec sa cible, ou à la liste « sans cible » avec sa raison. Une
entrée fautive trouvée par le fuzzing devient un essai de `fuzz/cibles/tests/regressions.rs`. Les
résultats d'une campagne (durée, exécutions, couverture, plantages) se consignent dans un rapport à
part, cité ici et à la ligne `IND-I5-04`.
