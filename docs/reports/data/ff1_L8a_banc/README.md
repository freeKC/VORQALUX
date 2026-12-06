# Pièces du lot L8a, banc sur l'appareil (`vq_fast_bench`)

Rapport : `docs/reports/FF1_L8a_banc_appareil.md`. Toutes les pièces viennent du PC de
développement (Windows, session DÉVERROUILLÉE à chaque relevé, `LogonUI.exe` absent ; charge
relevée 0 à 19 %, mais d'autres agents compilaient et testaient en même temps : machine
possiblement chargée). **Aucune pièce ne vient du téléphone : tout coût sur l'appareil est NOT
RUN.** Images : caméra SYNTHÉTIQUE (`tools/ff1_croise.sh --mode pleine --code 3`, `vorqalux
fast-synth`, non calibrée) : SIMULATION pour le canal, TEST pour les coûts.

Binaire : construit depuis un instantané de HEAD e3ba121 (`git archive`) plus `crates/fast/devbench`,
empreinte des sources `c099f1b9e52c2b64`, empreinte de configuration `433090d0a14e7eaa`
(`prepare_manifeste.txt`), sauf les pièces `arbre_travail_*` (voir plus bas).

| Pièce | Contenu | Nature |
|---|---|---|
| `pc_info.json` | `vq_fast_bench info` sous Windows (32 fils logiques, pas d'épinglage) | TEST |
| `pc_stages_complet.{json,txt}` | `stages --repeat 3` sur la capture complète (81 images, 40 états, code 3) | TEST (images SIMULÉES) |
| `pc_stages_extrait.{json,txt}`, `pc_stages_extrait_reference.{json,txt}` | `stages --repeat 3` sur l'extrait de 26 images (rangs 20 à 45, 13 états) ; la seconde est la référence PC écrite par `prepare` | TEST |
| `pc_stages_copies2.{json,txt}` | `stages --copies 2 --detect-iso` (deux récepteurs simultanés, détection complète isolée) | TEST |
| `pc_ldpc.{json,txt}` | `ldpc` par défaut (codes 0 à 3, seuil et +1 dB, 1 et 2 fils, 64 blocs, 3 passes) | TEST, mots SYNTHÉTIQUES |
| `pc_ldpc_reference_32blocs.json` | empreintes LDPC de référence (1 fil, 32 blocs) écrites par `prepare` | TEST |
| `pc_ingest.{json,txt}` | `ingest` (30 Mio, code 3, états logiques) | TEST |
| `pc_thermal.json` | `thermal --seconds 12 --interval-s 4` (essai de la commande ; aucune température lisible sous Windows) | TEST |
| `compare_complet_vs_fastdecode.txt` | empreinte des états de `stages` (capture complète) contre `etats.csv` de `vorqalux fast-decode` | TEST : ACCORD |
| `compare_extrait_vs_fd.txt`, `compare_extrait_vs_fdplage.txt` | idem sur l'extrait, contre `fast-decode` sur l'extrait et sur la capture complète avec `--frames 20..46` | TEST : ACCORD |
| `fastdecode_*_etats.csv` | les trois `etats.csv` de `fast-decode` comparés | TEST |
| `prepare_controle_elf.txt` | contrôle de l'ELF Android par `tools/ff1_bench_phone.sh prepare` (DYN, PIE, LOAD 0x4000, NEEDED libc/libm/libdl, aucune importation réseau, taille) | TEST |
| `prepare_manifeste.txt` | SHA-256 des binaires et de l'extrait préparés | — |
| `faux_adb_journal.txt`, `faux_adb_resume.txt`, `faux_adb_compare_c0.txt` | enchaînement complet de `ff1_bench_phone.sh run` contre le FAUX adb (`crates/fast/devbench/tests/fake_adb.sh`, binaire Windows exécuté localement) | TEST de l'enchaînement, pas une mesure sur l'appareil |
| `arbre_travail_stages_{complet,suivi,suivi_n4}.{json,txt}` | `stages --markers complet|suivi [--register-every 4] --detect-iso`, binaire construit avec `--features suivi-marqueurs` contre l'ARBRE DE TRAVAIL (travail NON COMMITÉ d'un autre agent sur `crates/fast/src`, 8 fichiers modifiés) | TEST provisoire : preuve du point de raccord, chiffres à refaire sur le code commité |

**Pièces `final_*` (après la relecture, rapport §11)** : binaire construit depuis l'arbre de
travail corrigé (sources `dd9dc04da46336d9`), extrait RÉEL de la rafale F-r3 de la séance B (rangs
300 à 325, code 3, tenue 6 : REJEU pour le canal, TEST pour les coûts).

| Pièce | Contenu | Nature |
|---|---|---|
| `final_prepare_controle_elf.txt`, `final_prepare_manifeste.txt` | contrôle de l'ELF Android et SHA-256 de la préparation actuelle | TEST |
| `final_pc_stages_reference.{json,txt}` | référence PC : `stages --repeat 3`, réglages `complet` et `suivi_n2` côte à côte | TEST (REJEU d'images réelles) |
| `final_pc_realtime.{json,txt}` | `realtime` ×1, 10 s, sans épinglage (pour information) | TEST |
| `final_faux_adb_{resume,journal}.txt` | `ff1_bench_phone.sh run` complet contre le FAUX adb | TEST de l'enchaînement |
| `final_faux_adb_scenarios.txt` | codes de retour de tous les scénarios (refus, périmé, délai, dry-run) | TEST de l'enchaînement |

Les pièces de la première version (sans préfixe `final_`) restent pour mémoire ; `arbre_travail_*`
et `prepare_*` sont périmées (rapport §5.5 et §11).

Les jeux d'images (capture 672 Mo, extrait 216 Mo) ne sont pas dans le dépôt : l'extrait préparé
reste dans `D:/dev/VORQALUX/work/ff1/L8a/banc/prep/extrait/` pour la séance avec le téléphone
(l'extrait actuel vient de F-r3, rapport §11.1 ; l'extrait synthétique d'origine a été supprimé).
