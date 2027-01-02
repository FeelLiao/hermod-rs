package com.feelliao.hermod.plugins

import android.content.Context
import android.net.Uri
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract as Documents
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import java.io.File
import java.io.FileNotFoundException
import java.io.RandomAccessFile
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.util.UUID

/**
 * Only top-level picker selections have private placeholders. Descendant paths are lookup
 * keys for SAF objects, never opened as local paths. Confined to the SAF worker.
 */
internal class SendSelections(private val context: Context) {
    private data class Source(val root: File, val uri: Uri, val size: Long?)
    private class Directory(
        val root: File,
        val tree: Uri,
        val id: String,
        val depth: Int = 1,
        // All descendants of a selected tree share a cycle check and a single entry limit.
        val seen: MutableSet<String> = mutableSetOf(id),
        var children: Map<String, Boolean>? = null,
    )
    private val resolver = context.contentResolver
    private val roots = mutableSetOf<File>()
    private val sharedText = mutableSetOf<File>()
    private val sharedDocuments = mutableSetOf<File>()
    private val sources = mutableMapOf<File, Source>()
    private val materialized = mutableSetOf<File>()
    private val directories = mutableMapOf<File, Directory>()
    private val staging by lazy { File(context.cacheDir.canonicalFile, "hermod-send") }

    // Plain text has no source URI. Keep a private, short-lived UTF-8 file
    // with exactly the same retry and removal lifetime as a selected document.
    fun selectText(text: String): String {
        require(text.isNotBlank() && text.length <= 1_048_576)
        val slot = File(staging, UUID.randomUUID().toString())
        check(slot.mkdirs())
        val file = File(slot, "message.txt")
        try {
            file.writeText(text, Charsets.UTF_8)
            roots.add(file)
            sharedText.add(file)
            return file.path
        } catch (error: Exception) {
            slot.deleteRecursively()
            throw error
        }
    }

    fun select(uris: List<Uri>, folder: Boolean, shared: Boolean = false): List<String> {
        require(uris.size in 1..MAX_ENTRIES && (!folder || uris.size == 1))
        val created = mutableListOf<File>()
        try {
            for (uri in uris) {
                require(uri.scheme == "content")
                val tree = if (folder) Documents.getTreeDocumentId(uri) else null
                val document = if (tree != null) Documents.buildDocumentUriUsingTree(uri, tree) else uri
                val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
                val metadata = resolver.query(document, columns, null, null, null)?.use { cursor ->
                    if (!cursor.moveToFirst()) return@use null
                    val label = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME).takeIf { it >= 0 }
                        ?.let { cursor.getString(it) }
                    val length = cursor.getColumnIndex(OpenableColumns.SIZE).takeIf { it >= 0 && !cursor.isNull(it) }
                        ?.let { cursor.getLong(it) }?.takeIf { it >= 0 }
                    label to length
                }
                val size = metadata?.second
                val name = metadata?.first?.takeIf { it.isNotBlank() } ?: run {
                    require(shared)
                    "shared-" + (created.size + 1) + ".bin"
                }
                require(validName(name))
                val slot = File(staging, UUID.randomUUID().toString())
                check(slot.mkdirs())
                val root = File(slot, name)
                created.add(root)
                if (tree != null) {
                    check(root.mkdir())
                    directories[root] = Directory(root, uri, tree)
                } else {
                    placeholder(root, Source(root, uri, size))
                }
            }
            roots.addAll(created)
            if (shared) sharedDocuments.addAll(created)
            return created.map { it.path }
        } catch (error: Exception) {
            discard(created)
            throw error
        }
    }

    // Retry preflight only. A sparse placeholder can survive a revoked grant,
    // rename or deletion. Query one document per selected root, never its children.
    fun validateRoot(root: File) {
        require(root in roots && root == root.canonicalFile)
        if (root in sharedText) { check(root.isFile); return }
        if (root in sharedDocuments) {
            // A shared provider need not implement DocumentsContract or expose a MIME column.
            val source = requireNotNull(sources[root])
            check(root.isFile && (source.size == null || root.length() == source.size))
            // Leave one-shot provider streams unopened until the transfer.
            resolver.query(source.uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { cursor ->
                check(cursor.moveToFirst())
                val index = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (source.size != null && index >= 0 && !cursor.isNull(index)) {
                    check(cursor.getLong(index) == source.size)
                }
            }
            return
        }
        val directory = directories[root]
        val file = sources[root]
        val uri = if (directory != null) Documents.buildDocumentUriUsingTree(directory.tree, directory.id)
            else requireNotNull(file).uri
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE, Document.COLUMN_MIME_TYPE)
        checkNotNull(resolver.query(uri, columns, null, null, null)).use { cursor ->
            check(cursor.moveToFirst() && !cursor.extras.getBoolean(Documents.EXTRA_LOADING) &&
                cursor.extras.getString(Documents.EXTRA_ERROR) == null)
            val name = cursor.getString(cursor.getColumnIndexOrThrow(OpenableColumns.DISPLAY_NAME))
            val type = cursor.getColumnIndex(Document.COLUMN_MIME_TYPE).takeIf { it >= 0 }
                ?.let { cursor.getString(it) } ?: resolver.getType(uri)
            check(name == root.name && !type.isNullOrBlank())
            check((type == Document.MIME_TYPE_DIR) == (directory != null))
            check(if (directory != null) root.isDirectory else root.isFile)
            file?.size?.let { expected ->
                val index = cursor.getColumnIndexOrThrow(OpenableColumns.SIZE)
                check(!cursor.isNull(index) && cursor.getLong(index) == expected)
            }
        }
    }

    fun listDirectory(folder: File): Map<String, Boolean> {
        val directory = requireNotNull(directories[folder])
        directory.children?.let { return it }
        try {
            return listChildren(folder, directory).also { directory.children = it }
        } catch (error: Exception) {
            // A partial listing must never be mistaken for an empty or complete folder.
            reset(listOf(directory.root))
            throw error
        }
    }

    private fun listChildren(folder: File, directory: Directory): Map<String, Boolean> {
        val children = Documents.buildChildDocumentsUriUsingTree(directory.tree, directory.id)
        val entries = linkedMapOf<String, Boolean>()
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME,
            Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE)
        checkNotNull(resolver.query(children, columns, null, null, null)).use { cursor ->
            while (cursor.moveToNext()) {
                val child = cursor.getString(0)
                val name = cursor.getString(1)
                require(directory.depth < MAX_DEPTH && validName(name))
                require(directory.seen.size < MAX_ENTRIES && directory.seen.add(child))
                val target = File(folder, name)
                val isDirectory = cursor.getString(2) == Document.MIME_TYPE_DIR
                require(entries.put(name, isDirectory) == null)
                if (isDirectory) {
                    directories[target] = Directory(
                        directory.root, directory.tree, child, directory.depth + 1, directory.seen,
                    )
                } else {
                    val size = if (cursor.isNull(3)) null else cursor.getLong(3).takeIf { it >= 0 }
                    val uri = Documents.buildDocumentUriUsingTree(directory.tree, child)
                    sources[target] = Source(directory.root, uri, size)
                }
            }
            check(!cursor.extras.getBoolean(Documents.EXTRA_LOADING) &&
                cursor.extras.getString(Documents.EXTRA_ERROR) == null)
        }
        return entries
    }

    private fun placeholder(path: File, source: Source) {
        check(path.createNewFile())
        // Sparse length only. Never pass the placeholder itself to the transfer engine.
        source.size?.let { size -> RandomAccessFile(path, "rw").use { it.setLength(size) } }
        sources[path] = source
    }

    private fun materialize(target: File, source: Source, signal: CancellationSignal) {
        val temp = File.createTempFile(".copy-", null, target.parentFile)
        try {
            val asset = checkNotNull(resolver.openAssetFileDescriptor(source.uri, "r", signal))
            val bytes = asset.use {
                it.createInputStream().use { input ->
                    signal.setOnCancelListener { runCatching { input.close() } }
                    try {
                        temp.outputStream().use { output ->
                            val buffer = ByteArray(256 * 1024)
                            var copied = 0L
                            while (true) {
                                signal.throwIfCanceled()
                                val n = input.read(buffer)
                                if (n < 0) break
                                output.write(buffer, 0, n)
                                copied += n
                            }
                            copied
                        }
                    } finally {
                        signal.setOnCancelListener(null)
                    }
                }
            }
            signal.throwIfCanceled()
            check(source.size == null || source.size == bytes)
            Files.move(temp.toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING)
            materialized.add(target)
        } finally {
            temp.delete()
        }
    }

    fun ensureSingle(path: File, signal: CancellationSignal) {
        require(path in roots && path.isFile && path == path.canonicalFile)
        if (path !in sharedText) materialize(path, requireNotNull(sources[path]), signal)
    }

    // Snapshot mutable selection state on the SAF worker. Only immutable
    // references and the thread-safe resolver cross into descriptor workers.
    fun opener(path: File): () -> Pair<Long, ParcelFileDescriptor> {
        if (path in sharedText) {
            require(path == path.canonicalFile)
            return { path.length() to ParcelFileDescriptor.open(path, ParcelFileDescriptor.MODE_READ_ONLY) }
        }
        val source = requireNotNull(sources[path])
        return { open(source) }
    }

    private fun open(source: Source): Pair<Long, ParcelFileDescriptor> {
        // A provider can expose a pipe, or only an asset slice that cannot be opened as an fd.
        val descriptor = try {
            resolver.openFileDescriptor(source.uri, "r")
        } catch (_: FileNotFoundException) {
            null
        }
        if (descriptor != null) {
            val actual = descriptor.statSize
            val size = source.size ?: actual
            if (size >= 0) {
                if (actual < 0 || actual == size) return size to descriptor
                descriptor.close()
                error("Document size changed since selection")
            }
        }
        // TAR needs a length before the contents. Keep a one-shot pipe open and only
        // materialize this member. Unlink its temporary copy before returning the fd.
        val stream = if (descriptor != null) ParcelFileDescriptor.AutoCloseInputStream(descriptor)
            else checkNotNull(resolver.openInputStream(source.uri))
        return stream.use { input ->
            val temp = File.createTempFile(".member-", null, staging)
            try {
                val bytes = temp.outputStream().use { input.copyTo(it) }
                check(source.size == null || source.size == bytes)
                bytes to ParcelFileDescriptor.open(temp, ParcelFileDescriptor.MODE_READ_ONLY)
            } finally {
                temp.delete()
            }
        }
    }

    fun cleanup(paths: List<String>, retry: Boolean = false) {
        val selected = paths.map(::File).filter { it in roots }
        if (retry) reset(selected) else discard(selected)
    }

    // Never reuse archive member listings or a materialized single-file copy.
    // The new attempt reads the original URI again under its existing SAF grant.
    private fun reset(selected: List<File>) {
        val retry = selected.toHashSet()
        directories.entries.removeAll { it.value.root in retry && it.key != it.value.root }
        sources.entries.removeAll { it.value.root in retry && it.key != it.value.root }
        for (root in selected) {
            directories[root]?.let { directories[root] = Directory(root, it.tree, it.id) }
            if (root in materialized) {
                val source = requireNotNull(sources[root])
                require(root.isFile && root == root.canonicalFile)
                RandomAccessFile(root, "rw").use {
                    it.setLength(0)
                    it.setLength(source.size ?: 0)
                }
                materialized.remove(root)
            }
        }
    }

    private fun discard(selected: List<File>) {
        val removed = selected.toHashSet()
        roots.removeAll(removed)
        sharedText.removeAll(removed)
        sharedDocuments.removeAll(removed)
        materialized.removeAll(removed)
        sources.values.removeAll { it.root in removed }
        directories.values.removeAll { it.root in removed }
        var complete = true
        for (root in removed) {
            if (!checkNotNull(root.parentFile).deleteRecursively()) complete = false
        }
        check(complete) { "Cannot remove staged selection" }
    }

    private companion object {
        const val MAX_DEPTH = 64
        const val MAX_ENTRIES = 100_000
    }
}

internal fun validName(name: String) = name.isNotBlank() && name != "." && name != ".." &&
    name.none { it in "/\\\"" || it.isISOControl() } && name.toByteArray().size <= 255
