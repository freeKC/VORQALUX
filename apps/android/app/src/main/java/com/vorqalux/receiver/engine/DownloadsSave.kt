package com.vorqalux.receiver.engine

import android.content.ContentResolver
import android.content.ContentValues
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.annotation.RequiresApi
import java.io.File
import java.io.IOException

/** Copie vérifiée dans Téléchargements : adresse de l'entrée, nom final donné par le système, type. */
data class DownloadsCopy(val uri: Uri, val displayName: String, val mimeType: String, val result: ExportResult)

/** La copie relue ne correspond pas au fichier reçu (l'entrée a été retirée de Téléchargements). */
class CopyMismatchException(val result: ExportResult) : IOException("copie relue différente du fichier reçu")

/**
 * Copie du fichier reçu dans les Téléchargements du téléphone (Android 10 et plus, collection
 * Downloads, AUCUNE autorisation : l'application ne fait qu'ajouter sa propre entrée).
 *
 * L'entrée est créée « en attente » (IS_PENDING = 1 : invisible des autres applications), remplie
 * et relue ([SafExport.export], empreinte comparée à celle annoncée), puis publiée (IS_PENDING = 0).
 * Le système choisit le nom final (« nom (1).ext » si le nom existe déjà) : il est relu après la
 * publication. Tout échec (place, refus du système, relecture différente, annulation) retire
 * l'entrée créée ; le fichier source, dans le stockage privé, n'est jamais modifié.
 */
@RequiresApi(Build.VERSION_CODES.Q)
object DownloadsSave {
    fun save(
        resolver: ContentResolver,
        source: File,
        displayName: String,
        mimeType: String,
        expectedSha256: String,
        progress: (phase: String, done: Long, total: Long) -> Unit,
        cancelled: () -> Boolean,
    ): DownloadsCopy {
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, displayName)
            put(MediaStore.MediaColumns.MIME_TYPE, mimeType)
            put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val collection = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val uri = resolver.insert(collection, values) ?: throw IOException("entrée refusée par le système (Downloads)")
        try {
            val res = SafExport.export(resolver, source, uri, expectedSha256, cancelled, progress)
            if (!res.verified) throw CopyMismatchException(res)
            val publish = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
            if (resolver.update(uri, publish, null, null) < 1) throw IOException("publication refusée par le système (IS_PENDING)")
            return DownloadsCopy(uri, queryName(resolver, uri) ?: displayName, mimeType, res)
        } catch (e: Throwable) {
            try {
                resolver.delete(uri, null, null)
            } catch (d: Throwable) {
                e.addSuppressed(d)
            }
            throw e
        }
    }

    private fun queryName(resolver: ContentResolver, uri: Uri): String? = try {
        resolver.query(uri, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0)?.takeIf { it.isNotBlank() } else null
        }
    } catch (e: Exception) {
        null
    }
}
