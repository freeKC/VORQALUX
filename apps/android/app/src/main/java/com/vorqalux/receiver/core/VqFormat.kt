package com.vorqalux.receiver.core

/**
 * Arithmétique du format de transport (lue dans les crates, sans les modifier) :
 * - chunk de 262 144 octets (vq-content `CHUNK_SIZE`), nombre de chunks C = ⌈taille / 262 144⌉,
 *   au moins 1 (vq-content `prepare.rs`) ;
 * - profondeur de Merkle d = ⌈log2 C⌉ (0 pour C = 1), enregistrement F = 262 144 + 32·d octets,
 *   IDENTIQUE pour tous les chunks, le dernier compris (bourré de zéros) (vq-wire
 *   `ManifestV1::record_len`) ;
 * - symboles de 256 octets, K = ⌈F / 256⌉ symboles sources par chunk (vq-wire
 *   `symbols_per_block`, vq-fountain `BlockParams`) : 1 024 pour C = 1, 1 025 pour 2 ≤ C ≤ 256,
 *   1 026 de 257 à 65 536 chunks.
 * Un chunk se reconstruit avec K symboles distincts (sources ou réparations, RaptorQ ; un léger
 * surplus est parfois nécessaire) : il faut donc au moins C·K symboles pour tout le fichier.
 */
object VqFormat {
    const val CHUNK_SIZE = 262_144L
    const val SYMBOL_SIZE = 256L

    /** Nombre de chunks d'un fichier de [fileSize] octets (au moins 1). */
    fun chunkCount(fileSize: Long): Long = maxOf(1L, (fileSize.coerceAtLeast(0) + CHUNK_SIZE - 1) / CHUNK_SIZE)

    /** Profondeur de Merkle d = ⌈log2 C⌉ (0 pour C ≤ 1). */
    fun merkleDepth(chunkCount: Long): Int = if (chunkCount <= 1) 0 else 64 - java.lang.Long.numberOfLeadingZeros(chunkCount - 1)

    /** K : symboles sources par chunk (identique pour tous les chunks). */
    fun symbolsPerChunk(chunkCount: Long): Long {
        val f = CHUNK_SIZE + 32L * merkleDepth(chunkCount)
        return (f + SYMBOL_SIZE - 1) / SYMBOL_SIZE
    }

    /** Symboles nécessaires (au moins) pour tout le fichier : C·K. */
    fun neededSymbols(chunkCount: Long): Long = chunkCount.coerceAtLeast(1) * symbolsPerChunk(chunkCount)

    /** Symboles nécessaires pour un fichier de [fileSize] octets. */
    fun neededSymbolsForSize(fileSize: Long): Long = neededSymbols(chunkCount(fileSize))
}
