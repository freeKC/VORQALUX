# VORQALUX 0.3 — Qualification complémentaire

Appliquer BENCHMARK.md intégralement. Ajouter les tests suivants ; tous sont NOT RUN sauf les oracles explicitement consignés dans VERIFICATION.txt. Même flux TX pour tous les RX, même matériel et budget d'émission pour comparaisons. 5 répétitions physiques au minimum, 100 seeds appariées pour les simulations. Rapporter tous les échecs et temps censurés. Les tests de laboratoire n'autorisent pas une revendication de débit réel.

| ID | Test | Preuve / critère de passage |
|---|---|---|
| Q21 | Identités et D1 | Oracle V3, parser streaming, catalogue tronqué, offsets incohérents, overflow, faux blob, rehash, cache absent et fichier vide. |
| Q22 | Cache durable | Crash avant/après fsync, quota, cache corrompu, pin, eviction, disque plein ; aucun chunk VERIFIED perdu. |
| Q23 | D1 -> V1 | Même blob à deux offsets ; preuves nouvelles vérifiées ; aucun réemploi d'ancienne preuve ou ESI entre manifestes. |
| Q24 | Code produit | XOR 2D/3D oracle ; RS réel ; effacements structurés, rectangles irrécupérables ; comparaison FEC1D entrelacé à budget égal. |
| Q25 | Pollution des réparations | CRC valide mais payload faux, preuve erronée, provenance ; aucune publication fausse, quarantaine bornée. |
| Q26 | Tail sans retour | 0/5/10/20 % extérieur, degrés mixtes et LRC, 95->100 %, coût IO et temps total ; objectif R8 −30 % p95 tail sans +10 % temps total. |
| Q27 | Cache chaud / delta | 0/25/50/90/99 % recouvrement, insertion/décalage, fixe vs FastCDC, même émission RX froid et chaud, catalogue et coût IO inclus. |
| Q28 | Preuves | Merkle/multiproof vs KZG si implémenté ; taille totale, temps CPU/RAM, pollution, test rejet de preuve ; pas de preuve XOR faussement validée. |
| Q29 | Abstraction acquisition | Même corpus via ReplaySource et Camera2Source ; rotation, row/pixel stride, buffers, frame drops, métadonnées absentes, pause/reprise et source changée. |
| Q30 | Compression vidéo | H.264/HEVC/AV1/AV2 disponible ; versions exactes, résolution, cadence, QP/bitrate, 4:2:0, seek, GOP ; CRC/BER/B seul/hash final. |
| Q31 | Mouvement et visibilité | 20 phases, écran 10/25/50/80 % de surface, angle, mouvement tête, occultation, blur, recadrage ; temps acquisition/relock, débit mural. |
| Q32 | Lunettes | Modèle, SDK, OS, permissions, source brute/compressée, réseau requis ou non, cadre et FPS réels ; 1 Mio puis 100 Mio physique, reprise et SHA. NOT RUN si aucun appareil. |
| Q33 | Zéro retour | Strict : APK sans INTERNET, radios désactivées, TX isolé. Compagnon (si approuvé) : lien interne déclaré et vérifié, aucun canal vers TX, test séparé, jamais présenté comme strict. |
| Q34 | Multi-RX | Smartphone faible, fort et wearable/replay si disponible ; même séquence TX ; autonomie B, mêmes SHA, aucune négociation. |
| Q35 | Co-optimisation | Ablations Haar/DCT/binaire, temporalité, FEC, adaptation, cache ; mêmes budgets, Pareto B/fort/tail/énergie, cibles H1–H7 documentées. |
| Q36 | Confort et confidentialité | Arrêt immédiat, scintillement mesuré si possible, mode Stable, pas de capture de fond, aucune trace brute par défaut, permissions respectées. |

## Matrice matérielle minimale

| Classe | Candidats à mesurer | Limites à consigner |
|---|---|---|
| PC TX | 1080p60 SDR portable, puis 120 Hz / 4K si disponibles | VSync, VRR, PWM, pixel response, taille projetée, HDR |
| Android RX | 720p/1080p30, 60 FPS ou 4K seulement si support effectif | Exposition, focus, capteur, cadence, température, RSS |
| Wearable RX strict | Appareil autonome avec API caméra locale | Permissions, frames et métadonnées réellement disponibles |
| Wearable compagnon | SDK Meta / Android XR selon appareil et validation | Appairage, réseau, compression, restrictions, limites internes |
| Replay | PNG + vidéo décodée, seek et frame loss | Codec/versions, timestamps, gamut, couleur et scaling |

Ajouter aux traces JSONL V2 : source_kind, source_id pseudonyme local, clock_id, codec_hint, actual_pixel_format, exposure_ns, readout_skew_ns, ROI dimensions, estimated_cell_pitch, active_lanes, time_to_lock_ms, time_to_relock_ms, recovered_tile_count, cache_verified_bytes, optical_verified_bytes, catalog_bytes, repair_degree, repair_io_bytes, rank_proxy, energy_joules si mesuré, FEC profile, mode strict/companion, reasons de drop. Valeurs indisponibles null. Débit optique ne compte pas les octets du cache ; présenter séparément débit apparent de complétion (cache inclus), débit optique utile, débit mural et temps final. Une réception interrompue ne doit pas afficher un débit artificiel élevé au retour grâce au cache. Tous les résultats sont attachés à un commit et à un profil.

## Critère de livraison à l'utilisateur

Dès M3, livrer EXE Windows et APK arm64 si environnement disponible, instructions de sideload/build, vidéo de démonstration facultative et procédure de mesure matérielle réelle. Tests 1 Mio puis 100 Mio depuis fichier choisi, couper et relancer, comparer SHA des deux fichiers. Développer les nouvelles pistes derrière flags. Avant claim « lunettes compatibles », exécuter Q32 sur modèle précis ; avant claim « gigaoctets », exécuter ≥1 Gio physique vérifié ; avant claim de rupture, publier comparaison à matériel égal. Si aucun matériel n'est disponible, le résultat reste NOT RUN et le protocole de test est livré.
