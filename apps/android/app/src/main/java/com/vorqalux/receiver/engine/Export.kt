package com.vorqalux.receiver.engine

import android.content.ContentResolver
import android.net.Uri
import java.io.File
import java.io.FileInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.security.MessageDigest

/** Copie en continu avec SHA-256 (tampon fixe, aucun fichier entier en mémoire). */
object StreamCopy {
    const val BUFFER = 1 shl 20

    fun hex(b: ByteArray): String = b.joinToString("") { "%02x".format(it.toInt() and 0xff) }

    /**
     * Copie [input] vers [output] et rend (octets copiés, SHA-256 hexadécimal des octets lus).
     * [progress] reçoit le cumul copié ; [cancelled] interrompt la copie (IOException).
     */
    fun copyWithSha(
        input: InputStream,
        output: OutputStream,
        progress: (Long) -> Unit = {},
        cancelled: () -> Boolean = { false },
    ): Pair<Long, String> {
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(BUFFER)
        var total = 0L
        while (true) {
            if (cancelled()) throw IOException("copie annulée")
            val n = input.read(buf)
            if (n < 0) break
            if (n == 0) continue
            md.update(buf, 0, n)
            output.write(buf, 0, n)
            total += n
            progress(total)
        }
        output.flush()
        return total to hex(md.digest())
    }

    /** SHA-256 en continu d'un flux ; rend (octets lus, empreinte). */
    fun sha256(input: InputStream, progress: (Long) -> Unit = {}): Pair<Long, String> {
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(BUFFER)
        var total = 0L
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            md.update(buf, 0, n)
            total += n
            progress(total)
        }
        return total to hex(md.digest())
    }
}

/** Résultat d'un export SAF. */
data class ExportResult(
    val bytesWritten: Long,
    val sourceSha256: String,
    /** Empreinte relue depuis la destination ; null si la relecture n'a pas été possible. */
    val readBackSha256: String?,
    val readBackBytes: Long?,
    val expectedSha256: String,
    val readBackError: String?,
) {
    /** Copie vérifiée : source et relecture identiques au SHA-256 du manifeste. */
    val verified: Boolean
        get() = sourceSha256.equals(expectedSha256, true) && readBackSha256 != null &&
            readBackSha256.equals(expectedSha256, true) && readBackBytes == bytesWritten
}

/**
 * Export du fichier final vérifié vers l'emplacement choisi par l'utilisateur (Storage Access
 * Framework, ACTION_CREATE_DOCUMENT). Le fichier de session est conservé : il ne doit être
 * supprimé qu'après copie vérifiée (DOSSIER §8).
 */
object SafExport {
    fun export(
        resolver: ContentResolver,
        source: File,
        destination: Uri,
        expectedSha256: String,
        cancelled: () -> Boolean = { false },
        progress: (phase: String, done: Long, total: Long) -> Unit,
    ): ExportResult {
        val total = source.length()
        val (written, srcSha) = FileInputStream(source).use { input ->
            val out = resolver.openOutputStream(destination, "wt")
                ?: resolver.openOutputStream(destination)
                ?: throw IOException("destination inaccessible en écriture")
            out.use { o -> StreamCopy.copyWithSha(input, o, { progress("copie", it, total) }, cancelled) }
        }
        var rbSha: String? = null
        var rbBytes: Long? = null
        var rbError: String? = null
        try {
            resolver.openInputStream(destination)?.use { input ->
                val (n, sha) = StreamCopy.sha256(input) { progress("relecture", it, total) }
                rbSha = sha
                rbBytes = n
            } ?: run { rbError = "destination illisible (le fournisseur ne permet pas la relecture)" }
        } catch (e: SecurityException) {
            rbError = "relecture refusée par le fournisseur : ${e.message}"
        } catch (e: IOException) {
            rbError = "relecture impossible : ${e.message}"
        }
        return ExportResult(written, srcSha, rbSha, rbBytes, expectedSha256, rbError)
    }
}
