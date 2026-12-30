package com.feelliao.hermod.plugins

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract as Documents
import android.provider.DocumentsContract.Document
import android.webkit.MimeTypeMap
import java.io.File
import java.io.IOException
import java.text.Normalizer

/** One export owns a new tree. Never merge into or replace an existing document. */
internal class FolderExport(private val context: Context) {
    private val resolver = context.contentResolver
    private val created = mutableListOf<Pair<Uri, Boolean>>()
    private val ids = mutableSetOf<String>()

    class CleanupIncomplete(val folder: String) : IOException()

    fun write(root: File, tree: Uri): Uri {
        require(root == root.canonicalFile && root.isDirectory && validName(root.name))
        require(root.parentFile?.parentFile == File(context.cacheDir.canonicalFile, "hermod-export"))
        require(tree.scheme == "content" && Documents.isTreeUri(tree))
        val id = Documents.getTreeDocumentId(tree)
        val parent = Documents.buildDocumentUriUsingTree(tree, id)
        ids.add(id)
        val names = mutableSetOf<String>()
        val children = Documents.buildChildDocumentsUriUsingTree(tree, id)
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME)
        checkNotNull(resolver.query(children, columns, null, null, null)).use { cursor ->
            while (cursor.moveToNext()) {
                ids.add(cursor.getString(0))
                names.add(fold(cursor.getString(1)))
            }
            check(!cursor.extras.getBoolean(Documents.EXTRA_LOADING) &&
                cursor.extras.getString(Documents.EXTRA_ERROR) == null)
        }
        var name = root.name
        var n = 2
        while (fold(name) in names) name = root.name + " (" + n++ + ")"
        try {
            return copy(root, parent, name)
        } catch (error: Exception) {
            // SAF has no atomic commit. Remove only IDs created by this export, leaves first.
            var complete = true
            for ((uri, directory) in created.asReversed()) {
                if (!runCatching { removeCreated(uri, directory) }.getOrDefault(false)) {
                    complete = false
                }
            }
            if (!complete) throw CleanupIncomplete(name)
            throw error
        }
    }

    private fun removeCreated(uri: Uri, directory: Boolean): Boolean {
        // A provider may recursively delete a directory. Keep it if anyone added other files.
        if (directory) {
            val children = Documents.buildChildDocumentsUriUsingTree(uri, Documents.getDocumentId(uri))
            val columns = arrayOf(Document.COLUMN_DOCUMENT_ID)
            checkNotNull(resolver.query(children, columns, null, null, null)).use { cursor ->
                if (cursor.moveToFirst() || cursor.extras.getBoolean(Documents.EXTRA_LOADING) ||
                    cursor.extras.getString(Documents.EXTRA_ERROR) != null) return false
            }
        }
        return Documents.deleteDocument(resolver, uri)
    }

    private fun copy(file: File, parent: Uri, name: String): Uri {
        require(file == file.canonicalFile && validName(name))
        val directory = file.isDirectory
        require(directory || file.isFile)
        val mime = if (directory) Document.MIME_TYPE_DIR else
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase())
                ?: "application/octet-stream"
        val uri = checkNotNull(Documents.createDocument(resolver, parent, mime, name))
        check(uri.authority == parent.authority && ids.add(Documents.getDocumentId(uri)))
        created.add(uri to directory)
        // Providers can silently append an extension, normalize a name or resolve a race.
        val columns = arrayOf(Document.COLUMN_DISPLAY_NAME)
        checkNotNull(resolver.query(uri, columns, null, null, null)).use {
            check(it.moveToFirst() && it.getString(0) == name)
        }
        if (directory) {
            for (child in checkNotNull(file.listFiles())) copy(child, uri, child.name)
        } else {
            val expected = file.length()
            val written = file.inputStream().use { input ->
                checkNotNull(resolver.openOutputStream(uri, "w")).use { input.copyTo(it) }
            }
            check(written == expected)
        }
        return uri
    }

    private fun fold(name: String) = Normalizer.normalize(name, Normalizer.Form.NFC).lowercase()
}
