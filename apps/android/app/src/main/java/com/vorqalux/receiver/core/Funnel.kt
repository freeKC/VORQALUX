package com.vorqalux.receiver.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * Entonnoir de débits du cœur natif (champs `funnel` et `funnel_rates` de l'instantané,
 * contrat docs/TRACE_FUNNEL.md). Seuls les champs affichés sont modélisés ; les autres sont
 * ignorés à la lecture. Une grandeur absente ou `null` reste `null` et s'affiche `Format.UNKNOWN` : rien
 * n'est recalculé ici, les débits viennent du cœur natif (`Funnel::rates_since`).
 */
@Serializable
data class FunnelView(
    @SerialName("funnel_version") val funnelVersion: Long = 0,
    @SerialName("phy_frames_seen") val phyFramesSeen: Long? = null,
    @SerialName("phy_frames_demodulated") val phyFramesDemodulated: Long? = null,
    @SerialName("phy_frames_locked") val phyFramesLocked: Long? = null,
    @SerialName("phy_rs_attempts") val phyRsAttempts: Long? = null,
    @SerialName("phy_packets_valid") val phyPacketsValid: Long? = null,
    @SerialName("phy_rs_failures") val phyRsFailures: Long? = null,
    @SerialName("phy_low_snr") val phyLowSnr: Long? = null,
    @SerialName("phy_packets_dropped") val phyPacketsDropped: Long? = null,
    @SerialName("packets_accepted") val packetsAccepted: Long? = null,
    @SerialName("packets_manifest") val packetsManifest: Long? = null,
    @SerialName("packets_data") val packetsData: Long? = null,
    @SerialName("fragments_new") val fragmentsNew: Long? = null,
    @SerialName("fragments_duplicate") val fragmentsDuplicate: Long? = null,
    @SerialName("fragments_for_verified_chunks") val fragmentsForVerifiedChunks: Long? = null,
    @SerialName("symbols_completed") val symbolsCompleted: Long? = null,
    @SerialName("symbols_new") val symbolsNew: Long? = null,
    @SerialName("symbols_duplicate") val symbolsDuplicate: Long? = null,
    @SerialName("prebuffer_duplicates") val prebufferDuplicates: Long? = null,
    @SerialName("symbols_for_verified_chunks") val symbolsForVerifiedChunks: Long? = null,
    @SerialName("symbols_after_complete") val symbolsAfterComplete: Long? = null,
    @SerialName("decode_attempts") val decodeAttempts: Long? = null,
    @SerialName("decode_successes") val decodeSuccesses: Long? = null,
    @SerialName("bytes_verified") val bytesVerified: Long? = null,
    @SerialName("bytes_verified_optical") val bytesVerifiedOptical: Long? = null,
    @SerialName("bytes_verified_resumed") val bytesVerifiedResumed: Long? = null,
)

/** Débits (octet/s ou symbole/s) et rendements entre deux relevés (docs/TRACE_FUNNEL.md §4). */
@Serializable
data class FunnelRates(
    val seconds: Double? = null,
    @SerialName("brut_recu_correct_octet_s") val brutRecuCorrect: Double? = null,
    @SerialName("corrige_octet_s") val corrige: Double? = null,
    @SerialName("nouveaux_octet_s") val nouveaux: Double? = null,
    @SerialName("doublons_octet_s") val doublons: Double? = null,
    @SerialName("inutiles_octet_s") val inutiles: Double? = null,
    @SerialName("symboles_nouveaux_par_s") val symbolesNouveaux: Double? = null,
    @SerialName("symboles_doublons_par_s") val symbolesDoublons: Double? = null,
    @SerialName("symboles_inutiles_par_s") val symbolesInutiles: Double? = null,
    @SerialName("utile_final_octet_s") val utileFinal: Double? = null,
    @SerialName("rendement_verrouillage") val rendementVerrouillage: Double? = null,
    @SerialName("rendement_rs") val rendementRs: Double? = null,
    @SerialName("rendement_remise") val rendementRemise: Double? = null,
    @SerialName("rendement_nouveaute") val rendementNouveaute: Double? = null,
    @SerialName("rendement_symboles") val rendementSymboles: Double? = null,
    @SerialName("rendement_decodage") val rendementDecodage: Double? = null,
    @SerialName("rendement_utile") val rendementUtile: Double? = null,
    @SerialName("rendement_global") val rendementGlobal: Double? = null,
)

/** Tailles qui convertissent les compteurs en octets (P0 : 96, 60, 32, 8, 256). */
@Serializable
data class FunnelGeometry(
    @SerialName("codeword_bytes") val codewordBytes: Long = 0,
    @SerialName("packet_bytes") val packetBytes: Long = 0,
    @SerialName("fragment_payload_bytes") val fragmentPayloadBytes: Long = 0,
    @SerialName("fragments_per_symbol") val fragmentsPerSymbol: Long = 0,
    @SerialName("symbol_bytes") val symbolBytes: Long = 0,
)

/**
 * Débits instantanés (fenêtre glissante) et moyens de la session active : du rattachement de la
 * session (ou du premier accrochage si aucune session n'est rattachée depuis) jusqu'à la
 * complétion (`average_until_ms`, null tant qu'ils courent).
 */
@Serializable
data class FunnelRatesView(
    @SerialName("window_ms") val windowMs: Long? = null,
    val geometry: FunnelGeometry? = null,
    val instant: FunnelRates? = null,
    val average: FunnelRates? = null,
    @SerialName("average_basis") val averageBasis: String? = null,
    @SerialName("average_since_ms") val averageSinceMs: Long? = null,
    @SerialName("average_until_ms") val averageUntilMs: Long? = null,
)

/** Une ligne du tableau « Entonnoir » : étage, cumul (compteur brut), débit instantané, débit moyen. */
data class FunnelRow(val label: String, val cumul: String, val instant: String, val average: String)

/**
 * Tableau « Entonnoir » de l'écran Diagnostics, construit sans calcul à partir de l'instantané :
 * le cumul est le compteur natif (paquets, fragments, symboles, octets), les colonnes de débit
 * sont les débits natifs formatés.
 */
object FunnelTable {
    private fun symbolsPerS(v: Double?): String = if (v == null || v.isNaN()) Format.UNKNOWN else "${Format.number(v, 1)} /s"

    private fun sum(vararg v: Long?): Long? = if (v.any { it == null }) null else v.sumOf { it!! }

    /** Débits, de la capture aux octets prouvés. */
    fun rates(s: Snapshot): List<FunnelRow> {
        val f = s.funnel
        val i = s.funnelRates?.instant
        val a = s.funnelRates?.average
        return listOf(
            FunnelRow("Brut reçu correct", Format.count(f?.phyPacketsValid, "paquets"), Format.rate(i?.brutRecuCorrect), Format.rate(a?.brutRecuCorrect)),
            FunnelRow("Corrigé (RS + CRC)", Format.count(f?.phyPacketsValid, "paquets"), Format.rate(i?.corrige), Format.rate(a?.corrige)),
            FunnelRow("Nouveaux (fragments)", Format.count(f?.fragmentsNew, "fragments"), Format.rate(i?.nouveaux), Format.rate(a?.nouveaux)),
            FunnelRow("Doublons (fragments)", Format.count(f?.fragmentsDuplicate, "fragments"), Format.rate(i?.doublons), Format.rate(a?.doublons)),
            FunnelRow("Inutiles (chunk déjà vérifié)", Format.count(f?.fragmentsForVerifiedChunks, "fragments"), Format.rate(i?.inutiles), Format.rate(a?.inutiles)),
            FunnelRow("Symboles nouveaux", Format.count(f?.symbolsNew, "symboles"), symbolsPerS(i?.symbolesNouveaux), symbolsPerS(a?.symbolesNouveaux)),
            FunnelRow(
                "Symboles doublons",
                Format.count(sum(f?.symbolsDuplicate, f?.prebufferDuplicates), "symboles"),
                symbolsPerS(i?.symbolesDoublons),
                symbolsPerS(a?.symbolesDoublons),
            ),
            FunnelRow(
                "Symboles inutiles",
                Format.count(sum(f?.symbolsForVerifiedChunks, f?.symbolsAfterComplete), "symboles"),
                symbolsPerS(i?.symbolesInutiles),
                symbolsPerS(a?.symbolesInutiles),
            ),
            FunnelRow("Utile final (prouvé Merkle)", Format.bytes(f?.bytesVerifiedOptical), Format.rate(i?.utileFinal), Format.rate(a?.utileFinal)),
        )
    }

    /** Rendements d'étage en étage (sortie / entrée). */
    fun yields(s: Snapshot): List<FunnelRow> {
        val f = s.funnel
        val i = s.funnelRates?.instant
        val a = s.funnelRates?.average
        fun row(label: String, cumul: String, pick: (FunnelRates) -> Double?) =
            FunnelRow(label, cumul, Format.percent(i?.let(pick)), Format.percent(a?.let(pick)))
        return listOf(
            row("Verrouillage (images)", "${Format.count(f?.phyFramesLocked)} / ${Format.count(f?.phyFramesDemodulated)}") { it.rendementVerrouillage },
            row("RS (paquets valides / tentés)", "${Format.count(f?.phyPacketsValid)} / ${Format.count(f?.phyRsAttempts)}") { it.rendementRs },
            row("Remise au récepteur", Format.count(f?.packetsAccepted)) { it.rendementRemise },
            row("Nouveauté des fragments", Format.count(f?.fragmentsNew)) { it.rendementNouveaute },
            row("Symboles stockés / complétés", "${Format.count(f?.symbolsNew)} / ${Format.count(f?.symbolsCompleted)}") { it.rendementSymboles },
            row("Décodage", "${Format.count(f?.decodeSuccesses)} / ${Format.count(f?.decodeAttempts)}") { it.rendementDecodage },
            row("Utile / nouveaux", Format.bytes(f?.bytesVerifiedOptical)) { it.rendementUtile },
            // Même numérateur que le rendement : octets prouvés depuis l'optique (hors repris).
            row("Global (utile / brut reçu)", Format.bytes(f?.bytesVerifiedOptical)) { it.rendementGlobal },
        )
    }

    /** Durée de la fenêtre glissante, lue de l'instantané (`Format.UNKNOWN` si absente). */
    private fun windowSeconds(s: Snapshot): String =
        s.funnelRates?.windowMs?.let { if (it % 1000 == 0L) "${it / 1000}" else Format.number(it / 1000.0, 1) } ?: Format.UNKNOWN

    /** En-tête de la colonne des débits instantanés, d'après la fenêtre de l'instantané. */
    fun instantHeader(s: Snapshot): String = "Inst. ${windowSeconds(s)} s"

    /** Durées réellement couvertes par les deux colonnes de débit, et base du moyen. */
    fun spans(s: Snapshot): String {
        val r = s.funnelRates
        val inst = r?.instant?.seconds?.let { "${Format.number(it, 1)} s" } ?: Format.UNKNOWN
        val avg = r?.average?.seconds?.let { "${Format.number(it, 1)} s" } ?: Format.UNKNOWN
        val since = when (r?.averageBasis) {
            "temps_actif_depuis_rattachement_session" -> "depuis le rattachement de la session"
            "temps_actif_depuis_premier_accrochage" -> "depuis le premier accrochage"
            else -> "depuis une base inconnue"
        }
        val until = if (r?.averageUntilMs != null) ", arrêté à la complétion" else ""
        return "instantané sur $inst (fenêtre ${windowSeconds(s)} s), moyen sur $avg de réception active $since$until"
    }

    /**
     * Définition des étages, avec les tailles de la géométrie de l'instantané (P0 : 96, 60 et
     * 32 octets) : rien n'est codé en dur, un profil dense affiche ses propres tailles.
     */
    fun legend(s: Snapshot): String {
        val g = s.funnelRates?.geometry
        fun size(v: Long?) = v?.takeIf { it > 0 }?.toString() ?: Format.UNKNOWN
        return "Brut = mots de code de ${size(g?.codewordBytes)} octets acceptés par RS + CRC ; corrigé = " +
            "messages de ${size(g?.packetBytes)} octets ; nouveaux, doublons et inutiles = charges de " +
            "${size(g?.fragmentPayloadBytes)} octets des fragments ; utile final = octets prouvés par Merkle " +
            "depuis l'optique (par chunk entier). Une recapture n'est ni une perte ni un gain : la perte " +
            "par paquet émis exige le bilan de l'émetteur."
    }
}
