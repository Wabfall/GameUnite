package app.gameunite.android

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract

/**
 * Storage Access Framework helpers (spec §7.3): the user picks a tree once, GameUnite keeps the
 * permission and lists documents through [ContentResolver]. Nothing here asks for "all files
 * access".
 */
object Saf {
    const val EXTERNAL_AUTHORITY = "com.android.externalstorage.documents"

    /**
     * The `content://` documents an emulator intent carries, in its data or its extras. The read
     * grant of an intent only covers its data and clip data, while ES-DE passes the ROM in an
     * extra (Dolphin's `AutoStartFile`, Azahar's `SelectedGame`): each one is granted by name.
     */
    fun contentUris(values: List<String?>): List<String> =
        values.filterNotNull().filter { it.startsWith("content://") }.distinct()

    /**
     * The folders behind RetroArch's own `saf://<tree>/<path>` names, `%` and `/` escaped in the
     * tree: the whole folder is granted, RetroArch builds its document URIs from it.
     */
    fun retroarchTrees(values: List<String?>): List<String> =
        values.filterNotNull().filter { it.startsWith("saf://") }
            .map {
                it.removePrefix("saf://").substringBefore('/')
                    .replace("%2F", "/").replace("%25", "%")
            }
            .distinct()

    /** `/storage/<volume>/<path>` for internal and SD storage, `null` for another provider. */
    fun localPath(authority: String?, id: String): String? {
        if (authority != EXTERNAL_AUTHORITY) return null
        val colon = id.indexOf(':')
        if (colon <= 0) return null
        val volume = id.substring(0, colon)
        val path = id.substring(colon + 1).trimStart('/')
        val root = when {
            volume == "primary" -> "/storage/emulated/0"
            SD_VOLUME.matches(volume) -> "/storage/$volume"
            else -> return null
        }
        return if (path.isEmpty()) root else "$root/$path"
    }

    /**
     * The document id of a SAF URI, from its decoded path segments: a picked folder is
     * `tree/<id>` (its tree id; `DocumentsContract.getDocumentId` throws on it), a document is
     * `document/<id>` or `tree/<id>/document/<id>`. `null` for any other shape.
     */
    fun documentId(segments: List<String>): String? = when {
        segments.size >= 4 && segments[0] == "tree" && segments[2] == "document" -> segments[3]
        segments.size >= 2 && segments[0] == "document" -> segments[1]
        segments.size >= 2 && segments[0] == "tree" -> segments[1]
        else -> null
    }

    fun localPath(uri: Uri): String? =
        documentId(uri.pathSegments)?.let { localPath(uri.authority, it) }

    fun displayPath(uri: Uri): String = localPath(uri)
        ?: documentId(uri.pathSegments)
        ?: uri.toString()

    /** Children of `document` in the tree `tree`; hidden files are kept, the scanner skips them. */
    fun listTree(resolver: ContentResolver, tree: Uri, document: Uri): List<Map<String, Any?>> {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(
            tree,
            DocumentsContract.getDocumentId(document)
        )
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED
        )
        val out = mutableListOf<Map<String, Any?>>()
        resolver.query(children, projection, null, null, null)?.use { cursor ->
            val idAt = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
            val nameAt = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
            val mimeAt = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_MIME_TYPE)
            val sizeAt = cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_SIZE)
            val modifiedAt =
                cursor.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_LAST_MODIFIED)
            while (cursor.moveToNext()) {
                val id = cursor.getString(idAt)
                val mime = cursor.getString(mimeAt) ?: ""
                out.add(
                    mapOf(
                        "name" to (cursor.getString(nameAt) ?: ""),
                        "document" to DocumentsContract.buildDocumentUriUsingTree(tree, id)
                            .toString(),
                        "isDir" to (mime == DocumentsContract.Document.MIME_TYPE_DIR),
                        "size" to if (cursor.isNull(sizeAt)) 0L else cursor.getLong(sizeAt),
                        "modified" to if (cursor.isNull(modifiedAt)) {
                            null
                        } else {
                            cursor.getLong(modifiedAt) / 1000L
                        }
                    )
                )
            }
        }
        return out
    }

    /** The first `n` bytes of a document. */
    fun readHead(resolver: ContentResolver, document: Uri, n: Int): ByteArray? =
        resolver.openInputStream(document)?.use { input ->
            val buffer = ByteArray(n)
            var read = 0
            while (read < n) {
                val step = input.read(buffer, read, n - read)
                if (step <= 0) break
                read += step
            }
            buffer.copyOf(read)
        }

    fun treeDocument(tree: Uri): Uri =
        DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

    private val SD_VOLUME = Regex("^[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}$")
}
