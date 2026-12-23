package app.gameunite.android

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import java.io.File
import java.io.FileNotFoundException

/**
 * The private folder an emulator shares through Android's documents, once the player allowed it:
 * RetroArch keeps its cores there, and no other app can add one any other way.
 */
object AppFolder {
    const val CORE_SUFFIX = "_libretro_android.so"
    private const val UNFINISHED = ".gu-tmp"

    fun authority(packageName: String): String = "$packageName.documents"

    /** Where the system picker opens: RetroArch names this root after its own folder. */
    fun rootUri(packageName: String, dataDir: String): Uri =
        DocumentsContract.buildRootUri(authority(packageName), dataDir)

    /** The folder the player already allowed, for reading and writing. */
    fun allowed(resolver: ContentResolver, packageName: String): Uri? =
        resolver.persistedUriPermissions.firstOrNull {
            it.isReadPermission && it.isWritePermission && it.uri.authority == authority(packageName)
        }?.uri

    /** The app's whole folder, not one the player opened inside it or another app's. */
    fun isWhole(authority: String?, treeId: String, packageName: String): Boolean =
        authority == authority(packageName) && treeId.trimEnd('/').endsWith("/$packageName")

    /** `snes9x` for `snes9x_libretro_android.so`; `null` for any other file. */
    fun coreName(file: String): String? =
        file.takeIf { it.endsWith(CORE_SUFFIX) }?.removeSuffix(CORE_SUFFIX)

    fun cores(resolver: ContentResolver, tree: Uri): List<String> {
        val folder = child(resolver, tree, Saf.treeDocument(tree), "cores") ?: return emptyList()
        return Saf.listTree(resolver, tree, folder).mapNotNull { coreName(it["name"] as String) }
    }

    /** Copies `source` as `folder/name`, complete or not at all; a file already there is replaced. */
    fun put(resolver: ContentResolver, tree: Uri, folder: String, name: String, source: File) {
        val root = Saf.treeDocument(tree)
        val parent = child(resolver, tree, root, folder)
            ?: DocumentsContract.createDocument(
                resolver,
                root,
                DocumentsContract.Document.MIME_TYPE_DIR,
                folder
            )
            ?: throw FileNotFoundException("$folder could not be created")
        child(resolver, tree, parent, name + UNFINISHED)
            ?.let { DocumentsContract.deleteDocument(resolver, it) }
        val file = DocumentsContract.createDocument(
            resolver,
            parent,
            "application/octet-stream",
            name + UNFINISHED
        ) ?: throw FileNotFoundException("$name could not be created")
        try {
            val written = resolver.openOutputStream(file, "w")?.use { out ->
                source.inputStream().use { it.copyTo(out) }
            }
            if (written != source.length()) throw FileNotFoundException("$name was not written whole")
            child(resolver, tree, parent, name)
                ?.let { DocumentsContract.deleteDocument(resolver, it) }
            DocumentsContract.renameDocument(resolver, file, name)
        } catch (e: Exception) {
            runCatching { DocumentsContract.deleteDocument(resolver, file) }
            throw e
        }
    }

    private fun child(resolver: ContentResolver, tree: Uri, parent: Uri, name: String): Uri? =
        Saf.listTree(resolver, tree, parent)
            .firstOrNull { it["name"] == name }
            ?.let { Uri.parse(it["document"] as String) }
}
