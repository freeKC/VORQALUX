#!/usr/bin/env python3
"""Calculs préliminaires de l'étude comparée des familles de reconstruction (étiquette CALCUL).

Aucune mesure, aucun banc, aucun appel au moteur du projet : arithmétique sur des formules
sourcées (rapport `docs/reports/CODES_reconstruction_etude.md`, § 6, et notes de lecture du
dossier `notes/`) et sur des constantes relevées dans le code (fichiers et lignes cités dans le
rapport, § 2). Sortie déterministe sur la sortie standard ; la sortie archivée est
`calcul_familles.txt`, produite par :

    python -I -B -X utf8 calcul_familles.py > calcul_familles.txt

Bibliothèque standard seulement (math, sys).
"""

import math
import sys

# --- Constantes relevées dans le code (rapport § 2) -------------------------------------------
CHUNK = 262_144          # crates/wire/src/manifest.rs : CHUNK_SIZE
T = 256                  # crates/fountain/src/lib.rs l. 39 ; manifest.rs SYMBOL_SIZE
ESI_SPACE = 1 << 24      # crates/fountain/src/lib.rs l. 48
KMAX_RQ = 56_403         # crates/fountain/src/lib.rs l. 54 (RFC 6330 § 5.1.2)
SEG_RECORD = 268         # crates/rx/src/store.rs l. 75
EXTRA_PER_BLOCK = 1_100  # crates/rx/src/limits.rs l. 77
ACTIVE_DECODERS = 6      # crates/rx/src/limits.rs l. 71
TRACKED_BLOCKS = 256     # crates/rx/src/limits.rs l. 70 (12 octets par symbole suivi, l. 23)
DEDUP_BYTES = 12         # crates/rx/src/limits.rs l. 23
SLOT_BYTES = 12          # crates/rx/src/session.rs l. 12 (état par chunk)
EPS_PPM = 100_000        # crates/sched/src/fast.rs l. 97 (DEFAULT_EPSILON_PPM)
M_DEFAULT = 4            # code FF1 1, « défaut du produit », m = 4 (crates/softfec/src/code.rs l. 54)

KIB, MIB, GIB = 1 << 10, 1 << 20, 1 << 30
CORPUS = [
    ("512 Kio", 512 * KIB),
    ("1 Mio", 1 * MIB),
    ("4 Mio", 4 * MIB),
    ("12 Mio", 12 * MIB),
    ("100 Mio", 100 * MIB),
    ("1 Gio", 1 * GIB),
    ("10 Gio", 10 * GIB),
    ("100 Gio", 100 * GIB),
]


def chunk_count(s):
    """C = max(1, ceil(S / 262144)) (manifest.rs, chunk_count_for)."""
    return max(1, -(-s // CHUNK))


def merkle_depth(c):
    """d = 0 si C <= 1, sinon nombre de bits de C - 1 (manifest.rs l. 205-211)."""
    return 0 if c <= 1 else (c - 1).bit_length()


def record_len(c):
    """F = 262144 + 32 d (manifest.rs l. 214-216)."""
    return CHUNK + 32 * merkle_depth(c)


def k_of(c):
    """K = ceil(F / 256) (manifest.rs l. 219-222)."""
    return -(-record_len(c) // T)


def p_full_rank(k, n, q):
    """P(rang k) d'une matrice k x n à coefficients uniformes indépendants sur GF(q), n >= k.

    Dérivation (rapport § 6.3) : on tire les n colonnes ; le rang vaut k si et seulement si les
    k lignes sont indépendantes ; la ligne i (i = 0..k-1) échappe au sous-espace de dimension i
    engendré par les précédentes avec probabilité 1 - q^(i - n). Produit de ces facteurs.
    Calcul en logarithmes pour la stabilité.
    """
    log_p = 0.0
    for i in range(k):
        log_p += math.log1p(-(float(q) ** (i - n)))
    return math.exp(log_p)


def expected_extra(k, q, m_max=60):
    """E[nombre de symboles au-delà de k pour atteindre le rang k] = somme_{m>=0} P(rang < k à k+m)."""
    return sum(1.0 - p_full_rank(k, k + m, q) for m in range(m_max))


def robust_soliton(k, c, delta):
    """Distribution robuste de soliton (définition : note c06). Rend (Z, degré moyen)."""
    r = c * math.log(k / delta) * math.sqrt(k)
    spike = int(round(k / r))
    rho = [0.0] * (k + 1)
    tau = [0.0] * (k + 1)
    rho[1] = 1.0 / k
    for i in range(2, k + 1):
        rho[i] = 1.0 / (i * (i - 1))
    for i in range(1, k + 1):
        if i < spike:
            tau[i] = r / (i * k)
        elif i == spike:
            tau[i] = r * math.log(r / delta) / k
    z = sum(rho[i] + tau[i] for i in range(1, k + 1))
    mean = sum(i * (rho[i] + tau[i]) for i in range(1, k + 1)) / z
    return r, spike, z, mean


def log_comb(n, k):
    return math.lgamma(n + 1) - math.lgamma(k + 1) - math.lgamma(n - k + 1)


def p_useful_exact(c, m, d):
    """C(m,1) C(C-m,d-1) / C(C,d) (RECHERCHE_V2.md § 4.1)."""
    if d > c or m < 1 or c - m < d - 1:
        return 0.0
    return math.exp(math.log(m) + log_comb(c - m, d - 1) - log_comb(c, d))


def main():
    # Fins de ligne LF quel que soit le système (sortie archivée identique octet pour octet).
    sys.stdout.reconfigure(newline="\n")
    print("# Calculs préliminaires, étude comparée des familles de reconstruction (CALCUL)")
    print("# Aucune mesure. Formules et constantes : rapport CODES_reconstruction_etude.md § 6.")
    print()

    print("## 1. Corpus : découpage actuel (chunks de 256 Kio, records RaptorQ indépendants)")
    print("taille | S (octets) | C | d | F | K | C*K symboles | surcoût du format (C*K*256 - S)/S")
    for name, s in CORPUS:
        c = chunk_count(s)
        f = record_len(c)
        k = k_of(c)
        ov = (c * k * T - s) / s
        print(f"{name} | {s} | {c} | {merkle_depth(c)} | {f} | {k} | {c * k} | {ov * 100:.3f} %")
    print()

    print("## 2. RaptorQ par chunk : bornes de RFC 6330 § 5.8 appliquées au nombre de chunks")
    print("Borne : échec à K' <= 1e-2, à K'+1 <= 1e-4, à K'+2 <= 1e-6 (note c01).")
    print("Lecture (HYPOTHÈSE, rapport § 2.3) : K symboles reçus + K'-K bourrages connus = K' connus.")
    print("h = symboles reçus au-delà de K. La RFC borne P(h >= 1), P(h >= 2), P(h >= 3) et rien au-delà :")
    print("la somme des trois bornes borne E[min(h, 3)], pas E[h] (queue au-delà de K'+2 : HYPOTHÈSE négligeable).")
    print("taille | C | chunks attendus > K (borne) | > K+1 (borne) | > K+2 (borne) | borne de E[min(h, 3)] par chunk (symboles)")
    e_extra = 1e-2 + 1e-4 + 1e-6
    for name, s in CORPUS:
        c = chunk_count(s)
        print(f"{name} | {c} | {c * 1e-2:.2f} | {c * 1e-4:.4f} | {c * 1e-6:.6f} | <= {e_extra:.6f} soit <= {e_extra / k_of(c) * 100:.5f} % de K")
    print("Rapprochement : T09 100 Gio, 1 623 échecs FEC pour 409 600 décodages réussis :")
    print(f"  1623 / 409600 = {1623 / 409600 * 100:.3f} % (SIMULATION logique, définition du compteur : rapport § 2.8)")
    print(f"Objet RaptorQ à un seul bloc source au plus : K'max * T = {KMAX_RQ * T} octets = {KMAX_RQ * T / MIB:.2f} Mio")
    print()

    print("## 3. Code linéaire aléatoire dense (RLNC dense) par chunk : rang plein")
    print("P(rang K avec K+m symboles), coefficients uniformes indépendants, K = 1026")
    k = 1026
    for q in (2, 256, 65536):
        row = " | ".join(f"m={m}: {p_full_rank(k, k + m, q):.6f}" for m in range(0, 6))
        print(f"GF({q}) | {row} | E[symboles en plus] = {expected_extra(k, q):.6f}")
    print("Mémoire de la matrice des coefficients K x K, K = 1026 :")
    print(f"  GF(2) : {k * k / 8:.0f} octets ; GF(256) : {k * k} octets ; GF(65536) : {2 * k * k} octets")
    print(f"  symboles du chunk K x T : {k * T} octets")
    print("Ordre de grandeur de l'élimination de Gauss (opérations sur les lignes, constante HYPOTHÈSE) :")
    ops_rows = k * k
    print(f"  ~K^2 = {ops_rows} combinaisons de lignes ; octets touchés ~K^2 (K/8 + T) en GF(2) = {ops_rows * (k / 8 + T):.3e}")
    print(f"  ~K^2 (K + T) en GF(256) = {ops_rows * (k + T):.3e}")
    print()

    print("## 4. Codes LT : distribution robuste de soliton, K = 1026 et fichier entier de 100 Gio")
    print("(Z : normalisation ; K*Z : nombre indicatif de symboles, lecture de MacKay NON VÉRIFIÉE, note c06)")
    for kk in (1026,):
        for c_, dl in ((0.01, 0.5), (0.03, 0.5), (0.1, 0.05), (0.2, 0.05)):
            r, spike, z, mean = robust_soliton(kk, c_, dl)
            print(f"K={kk} c={c_} delta={dl} | R={r:.2f} | pic K/R={spike} | Z={z:.4f} | K*Z={kk * z:.1f} (+{(z - 1) * 100:.1f} %) | degré moyen={mean:.2f}")
    k_file = 100 * GIB // T
    print(f"Fichier entier de 100 Gio à T = 256 : K = {k_file} symboles ; ln(K) = {math.log(k_file):.2f}")
    print("  (degré moyen d'un code LT pur de l'ordre de ln(K/delta) : HYPOTHÈSE d'ordre de grandeur, note c06 ;")
    print("   ne vaut pas pour un code Raptor, à degré moyen borné selon une source secondaire, note c07)")
    for out_rate in (100 * KIB, 1 * MIB, 10 * MIB):
        sym_s = out_rate / T
        print(f"  débit émis {out_rate // KIB} Kio/s = {sym_s:.0f} symboles/s ; x ln(K) = {sym_s * math.log(k_file):.0f} lectures aléatoires de 256 o/s à l'émetteur")
    print()

    print("## 5. Réparation entre chunks (R2-Stripe) : équation utile = exactement une inconnue")
    print("Approximation d p (1-p)^(d-1) (RECHERCHE_V2.md § 4.1) ; lectures de symboles connus par équation = d - 1")
    degrees = (1, 2, 4, 8, 16, 32, 64, 128)
    print("p | " + " | ".join(f"d={d}" for d in degrees))
    for p in (0.5, 0.1, 0.01, 0.001):
        print(f"{p} | " + " | ".join(f"{d * p * (1 - p) ** (d - 1):.4f}" for d in degrees))
    print("Valeur exacte C(m,1)C(C-m,d-1)/C(C,d), C = 400 (100 Mio), m = 4 (1 %) :")
    print(" | ".join(f"d={d}: {p_useful_exact(400, 4, d):.4f}" for d in degrees))
    print("Lectures de symboles connus (RECHERCHE_V2.md § 4.1 : équations à zéro inconnue redondantes,")
    print("à plusieurs inconnues différées ; le récepteur connaît par commits.log les chunks vérifiés")
    print("avant toute lecture), p = 1 %, approximation ci-dessus :")
    print("  par équation résolue dès réception : d - 1 (au plus ; moins si des symboles sont en RAM)")
    print("  par équation reçue, lectures immédiates seulement, (d-1)*P :")
    print("  " + " | ".join(f"d={d}: {(d - 1) * d * 0.01 * 0.99 ** (d - 1):.1f}" for d in degrees if d > 1))
    print("  lectures différées des équations stockées, devenues utiles plus tard : non calculées (SIMULATION, NOT RUN)")
    print("  borne haute d'un récepteur NAÏF qui lit d - 1 symboles pour CHAQUE équation reçue,")
    print("  rapportée à l'équation utile, (d-1)/P :")
    print("  " + " | ".join(f"d={d}: {(d - 1) / (d * 0.01 * 0.99 ** (d - 1)):.1f}" for d in degrees if d > 1))
    print()

    print("## 6. Codes produits à une parité par axe et RS par axe : rendement")
    for k1 in (8, 16, 32):
        print(f"XOR {k1}x{k1}+1 par axe, 2 axes : {k1 * k1 / ((k1 + 1) ** 2):.4f} ; 3 axes : {k1 ** 3 / ((k1 + 1) ** 3):.4f}")
    print(f"RS(18,16) par axe, 2 axes : {(16 / 18) ** 2:.4f} ; 3 axes : {(16 / 18) ** 3:.4f} (RECHERCHE_V3.md § 4.1 : 79,0 % et 70,2 %)")
    print()

    print("## 7. Espace des identifiants de symbole d'un chunk : code sans rendement (RaptorQ) ou MDS de longueur bornée")
    print("P0 : ESI de réparation K + (4e + voie) R + j, R = ceil(K/4) (DOSSIER.md § 7.1) : époques fraîches = (n_max - K) // (4 R).")
    print("FF1 : au tour t, les ESI d'un chunk partent de t E, E = Q + m, Q = m ceil((K + 2)(1 + eps) / m)")
    print("(crates/sched/src/fast.rs l. 424-431) ; le tour 0 porte aussi les sources ; espace des tours n_max sans")
    print("rattrapage (rho = 0, défaut), n_max / 2 avec rattrapage (rho > 0, l. 457-463) : tours = espace // E.")
    print("Pour un code à n_max identifiants autre que RaptorQ, même règle transposée (HYPOTHÈSE : moitié haute réservée au rattrapage).")

    def ff1_stride(k, m, eps_ppm):
        need = (k + 2) * (1_000_000 + eps_ppm)
        quota = -(-need // (1_000_000 * m)) * m
        return quota, quota + m

    q_t, e_t = ff1_stride(1024, 6, EPS_PPM)
    print(f"Contrôle contre le test fast.rs l. 1588-1591 (K = 1024, m = 6, eps = 10 %) : Q = {q_t}, E = {e_t} ;"
          f" (1<<24)//E = {(1 << 24) // e_t} ; (1<<23)//E = {(1 << 23) // e_t}")
    k = 1026
    r_p0 = -(-k // 4)
    per_epoch_p0 = 4 * r_p0
    q_ff1, e_ff1 = ff1_stride(k, M_DEFAULT, EPS_PPM)
    print(f"K = {k}, code FF1 1 (m = {M_DEFAULT}), eps = 10 % : Q = {q_ff1}, E = {e_ff1} ; P0 : 4 voies x R = {per_epoch_p0} par époque")
    print("famille | identifiants au total (dont K sources) | identifiants de réparation | époques P0 fraîches | tours FF1 rho = 0 | tours FF1 rho > 0")
    for name, n_max in (("RaptorQ, ESI sur 24 bits", ESI_SPACE), ("RS sur GF(2^16), n <= 65535", 65_535), ("RS sur GF(2^8), n <= 255", 255)):
        repair = n_max - k
        if repair <= 0:
            print(f"{name} | {n_max} | n_max < K = {k} : un chunk de 256 Kio ne tient pas dans un mot de code | | |")
            continue
        print(f"{name} | {n_max} | {repair} | {repair // per_epoch_p0} | {n_max // e_ff1} | {(n_max // 2) // e_ff1}")
    print()

    print("## 8. Mémoire et disque du récepteur actuel (bornes basses, sans doublons ni compaction)")
    k = 1026
    hot = (k + EXTRA_PER_BLOCK) * T
    print(f"Symboles gardés au plus par bloc : K + {EXTRA_PER_BLOCK} = {k + EXTRA_PER_BLOCK} ; x 256 o = {hot} octets ; x {ACTIVE_DECODERS} décodeurs actifs = {hot * ACTIVE_DECODERS} octets")
    print(f"Déduplication : {TRACKED_BLOCKS} blocs suivis x {DEDUP_BYTES} o par symbole : {TRACKED_BLOCKS * k * DEDUP_BYTES} octets à K symboles par bloc,"
          f" {TRACKED_BLOCKS * (k + EXTRA_PER_BLOCK) * DEDUP_BYTES} octets au plafond K + {EXTRA_PER_BLOCK}")
    w_seg = k * SEG_RECORD / CHUNK
    print(f"Écrit dans les segments par octet utile (K symboles exactement) : K*268/262144 = {w_seg:.4f}")
    print(f"Écrit en tout par octet utile (segments + file.part) >= {w_seg + 1:.4f}")
    print("Lu par octet utile >= 1,0000 (hachage final de file.part) ; + relecture du segment du groupe")
    print(f"  pour chaque bloc hors du LRU des décodeurs actifs : jusqu'à {w_seg:.4f} x (blocs du groupe portant des symboles), groupe de 8 blocs par défaut")
    for name, s in CORPUS:
        c = chunk_count(s)
        cap = s + s // 2 + 64 * MIB
        print(f"{name} : plafond temporaire 1,5 S + 64 Mio = {cap} octets ; minimum en segments C*K*268 = {c * k_of(c) * SEG_RECORD} octets ; état par chunk 12 C = {SLOT_BYTES * c} octets")


if __name__ == "__main__":
    main()
