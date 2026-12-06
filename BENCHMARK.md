# VORQALUX 0.2 — Plan de qualification

Ce plan définit les résultats attendus, pas les résultats acquis. Au départ, tous les tests produit sont NOT RUN. Les deux oracles constituent les seules vérifications exécutées lors de la rédaction du dossier.

## Mesure et protocole commun

Fixer avant le test : commit, version, profil, matériel, capteur et objectif, résolution/FPS demandés et effectifs, temps d'exposition, ISO, écran et taux de rafraîchissement, SDR/HDR, distance, angle, lumière ambiante, support/trépied, charge thermique, type de fichier, taille et hash attendu. Utiliser des données incompressibles seedées et un ZIP réel pour distinguer compression et transfert. Chronométrer la préparation TX, acquisition, première information valide, premier chunk vérifié, réception, pauses, finalisation/export. Mesurer débit utile = taille exacte vérifiée / temps actif ET / temps mur, jamais seulement paquets affichés. Pour les pauses, présenter les deux métriques. Mesurer CPU/RSS, espace temporaire maximum, IO, batterie/température si accessibles ; noter les inconnues. Limiter le nombre de points UI, pas les compteurs réels. Toute donnée de mesure reste locale.

| ID | Essai | Critère / preuve |
|---|---|---|
| Q01 | Oracles wire V1 / E3 | Concordance octet par octet ; corruption CRC détectée |
| Q02 | RaptorQ | Interop RFC 6330 ; pertes, reconstruction exacte, ESI et paramètres limites |
| Q03 | Fichier vide, 1 octet, 255/256/257, limite chunk ±1 | Manifestes, offsets, SHA, aucune allocation abusive |
| Q04 | Journal crash | Kill entre append, fsync, commit ; conserver chunks vérifiés ; récupération cohérente |
| Q05 | Transport 1/10/100 Gio logique | RSS et IO observées ; documenter ce qui est matériel/simulé |
| Q06 | P0 géométrie, pilote, gamma | Image synthétique et corpus ; RS/CRC ; toutes voies |
| Q07 | Haar récursif | 65 536 états mathématiques ; aucun clipping ; mesure B actif sous couches fines |
| Q08 | Phases indépendantes | 20 offsets min ; 10/30 % pertes et rafales ; rapport fin/censure |
| Q09 | Couverture | B seul + chaque voie testée ; fichier complet ; pas de morceaux exclusifs |
| Q10 | Windows TX / Android RX | Fichier 1 Mio puis 100 Mio physique ; SHA et UI réelle |
| Q11 | Reprise physique | Interruption à 15/60/95 %, redémarrage, même manifeste ; pas de perte de chunks vérifiés |
| Q12 | Deux récepteurs | Même émission, capacités différentes, aucun changement TX ; les deux hashes exacts |
| Q13 | Baselines | QR animé, libcimbar, Decimen, PrismFlow si exécutables ; même matériel/payload |
| Q14 | R1 | Gain en uniques/s, doublons, couverture ; coût CPU et journal |
| Q15 | R2 | 100 seeds min ; budget émis égal ; tail p95, taux de fin, coût IO et RAM |
| Q16 | R3 | Comparaison rejet global vs tuiles/effacements ; gains et erreurs mesurés |
| Q17 | R4 | Adaptation RX-only vs réglage fixe ; débit vérifié, thermique, oscillations |
| Q18 | Limites et hostile | Fuzz, tailles, faux manifestes, collision tag simulée, disque plein, corruption |
| Q19 | Endurance | 30 min min et ≥1 Gio physique validé ; 10 Gio si faisable ; température et hash |
| Q20 | Zéro retour | Inspection manifest APK, dépendances, appels réseau et essai radios désactivées |

## Traces minimales JSONL

Une ligne par événement ou intervalle avec run_id, monotonic_ns, utc facultatif, git_commit, profile, source (simulation ou matériel), event, lane, frame_id si connu, fps_effective, packets_valid, unique_symbols, duplicate_symbols, verified_bytes, partial_chunks, verified_chunks, rs_failures, dropped_frames, rss_bytes, disk_temp_bytes, thermal_status, cpu_time_ns. Les champs indisponibles sont null, jamais fabriqués. Événements `start`, `lock`, `progress`, `pause`, `resume`, `complete`, `fail`; résultat final attendu/réel SHA, taille, statut PASS/FAIL/NOT_RUN et raison. Ne pas journaliser le contenu brut des fichiers ni les chemins personnels sans nécessité.

## Analyse

Répéter au moins cinq runs par configuration matérielle, randomiser l'ordre ; publier résultats individuels, médiane, dispersion et p95 avec réserve sur petit n. Pour les simulations de tail, ≥100 seeds, mêmes seeds et pertes appariées pour les variantes, publier proportion de runs terminés dans le budget et temps censurés. Ne calculer un p95 conditionnel aux seuls succès qu'en le signalant. Comparer à octets émis, temps, profil optique et puissance identiques quand possible. Rapport distinct temps de fin et débit soutenu. Tests d'ablation : sans détails, sans temporalité, sans R2, sans soft, adaptation fixe. Ne pas accepter un gain de proxy sans avantage réel. Les critères chiffrés de RECHERCHE_V2 sont des objectifs de R&D, pas des résultats acquis.
