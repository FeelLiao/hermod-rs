package org.hermod.transfer

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.StatFs
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResult
import app.tauri.PermissionState
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.nio.file.Files
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications")
    ]
)
class HermodPlatformPlugin(private val activity: Activity) : Plugin(activity) {
    private val io = Executors.newSingleThreadExecutor()
    private var operationId: String? = null
    private var operationKind: String? = null
    private var exportSource: File? = null
    private var cancelled = AtomicBoolean(false)

    @Command
    fun getSupportDirectory(invoke: Invoke) {
        try {
            val root = File(activity.filesDir, "hermod")
            check(root.isDirectory || root.mkdirs()) { "Cannot create application support directory" }
            val ret = JSObject()
            ret.put("path", root.canonicalPath)
            invoke.resolve(ret)
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Cannot resolve support directory")
        }
    }

    @Command
    fun pickSource(invoke: Invoke) {
        val opId = invoke.getArgs().getString("operationId")
        if (opId.isNullOrBlank() || opId.length > 128) {
            invoke.reject("Unique operationId is required")
            return
        }
        operationId = opId
        operationKind = "pickSource"
        cancelled = AtomicBoolean(false)
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            type = "*/*"
            addCategory(Intent.CATEGORY_OPENABLE)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        startActivityForResult(invoke, intent, "onPickSourceResult")
    }

    @ActivityCallback
    fun onPickSourceResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null || cancelled.get()) {
            invoke.resolveObject(null)
            return
        }
        io.execute {
            try {
                val staged = stageDocument(uri)
                if (cancelled.get()) {
                    staged["path"]?.let { File(it).delete() }
                    invoke.resolveObject(null)
                } else {
                    val ret = JSObject()
                    ret.put("path", staged["path"])
                    ret.put("name", staged["name"])
                    invoke.resolve(ret)
                }
            } catch (error: Exception) {
                invoke.reject(error.message ?: "Source staging failed")
            }
        }
    }

    @Command
    fun releaseStagedSource(invoke: Invoke) {
        try {
            val path = invoke.getArgs().getString("path") ?: throw IllegalArgumentException("path is required")
            val file = File(path)
            val directory = File(activity.filesDir, "source-staging")
            val root = directory.canonicalFile
            val canonical = file.canonicalFile
            require(
                !Files.isSymbolicLink(directory.toPath()) &&
                    canonical.path !in HermodTransferCoordinator.exportSources &&
                    file.isAbsolute &&
                    file.absolutePath == canonical.path &&
                    canonical.parentFile == root &&
                    Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}-.*").matches(file.name) &&
                    !Files.isSymbolicLink(file.toPath())
            ) { "Not an owned staging file" }
            val ret = JSObject()
            ret.put("ok", canonical.isFile && canonical.delete())
            invoke.resolve(ret)
        } catch (error: Exception) {
            invoke.reject(error.message ?: "Failed to release staged source")
        }
    }

    @Command
    fun exportFile(invoke: Invoke) {
        try {
            val args = invoke.getArgs()
            val opId = args.getString("operationId") ?: throw IllegalArgumentException("operationId is required")
            val path = args.getString("sourcePath") ?: throw IllegalArgumentException("sourcePath is required")
            val name = args.getString("name")
            val source = File(path)
            require(source.isAbsolute && source.isFile) { "sourcePath must be a readable local file" }
            val canonical = source.canonicalFile
            val roots = listOf(activity.filesDir.canonicalFile, activity.cacheDir.canonicalFile)
            require(roots.any { canonical.path.startsWith(it.path + File.separator) }) {
                "sourcePath must be app-private"
            }
            operationId = opId
            operationKind = "exportFile"
            cancelled = AtomicBoolean(false)
            exportSource = canonical
            HermodTransferCoordinator.exportSources.add(canonical.path)
            val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                type = "application/octet-stream"
                addCategory(Intent.CATEGORY_OPENABLE)
                putExtra(Intent.EXTRA_TITLE, safeName(name ?: source.name))
            }
            startActivityForResult(invoke, intent, "onExportFileResult")
        } catch (error: Exception) {
            exportSource?.let { HermodTransferCoordinator.exportSources.remove(it.path) }
            exportSource = null
            invoke.reject(error.message ?: "Export preparation failed")
        }
    }

    @ActivityCallback
    fun onExportFileResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        val source = exportSource
        exportSource = null
        if (result.resultCode != Activity.RESULT_OK || uri == null || source == null || cancelled.get()) {
            if (uri != null && result.resultCode == Activity.RESULT_OK) {
                deleteExport(uri)
            }
            if (source != null) HermodTransferCoordinator.exportSources.remove(source.path)
            val ret = JSObject()
            ret.put("ok", false)
            invoke.resolve(ret)
            return
        }
        io.execute {
            try {
                activity.contentResolver.openOutputStream(uri, "wt")?.use { output ->
                    source.inputStream().use { input -> copyChunks(input, output, false) }
                } ?: throw IOException("Document provider did not open an output stream")
                val ret = JSObject()
                ret.put("ok", true)
                invoke.resolve(ret)
            } catch (error: Exception) {
                deleteExport(uri)
                invoke.reject(error.message ?: "Export write failed")
            } finally {
                HermodTransferCoordinator.exportSources.remove(source.path)
            }
        }
    }

    @Command
    fun startTransferService(invoke: Invoke) {
        val opId = invoke.getArgs().getString("operationId")
        if (opId.isNullOrBlank()) {
            invoke.reject("operationId is required")
            return
        }
        operationId = opId
        operationKind = "startTransferService"
        cancelled = AtomicBoolean(false)
        if (getPermissionState("notifications") != PermissionState.GRANTED &&
            activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissionForAlias("notifications", invoke, "onNotificationPermission")
            return
        }
        startServiceFor(invoke, opId)
    }

    @PermissionCallback
    fun onNotificationPermission(invoke: Invoke) {
        val opId = operationId
        if (getPermissionState("notifications") == PermissionState.GRANTED && opId != null && !cancelled.get()) {
            startServiceFor(invoke, opId)
        } else {
            val ret = JSObject()
            ret.put("ok", false)
            invoke.resolve(ret)
        }
    }

    private fun startServiceFor(invoke: Invoke, opId: String) {
        HermodTransferCoordinator.startTransfer(activity, opId) { ready ->
            val ret = JSObject()
            ret.put("ok", ready && !cancelled.get())
            invoke.resolve(ret)
        }
    }

    @Command
    fun stopTransferService(invoke: Invoke) {
        val args = invoke.getArgs()
        val opId = args.getString("operationId")
        val reason = args.getString("reason") ?: "completed"
        HermodTransferCoordinator.stopTransfer(activity, opId, reason) { ok ->
            val ret = JSObject()
            ret.put("ok", ok)
            invoke.resolve(ret)
        }
    }

    @Command
    fun cancelPlatformOperation(invoke: Invoke) {
        val opId = invoke.getArgs().getString("operationId")
        val matches = opId != null && opId == operationId
        if (matches) {
            cancelled.set(true)
            if (operationKind == "startTransferService") {
                HermodTransferCoordinator.stopTransfer(activity, opId, "cancelled")
            }
        }
        val ret = JSObject()
        ret.put("ok", matches)
        invoke.resolve(ret)
    }

    private fun stageDocument(uri: Uri): Map<String, String> {
        var staged: File? = null
        try {
            var name = "source.bin"
            var size: Long? = null
            activity.contentResolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (nameIndex >= 0 && !cursor.isNull(nameIndex)) name = safeName(cursor.getString(nameIndex))
                    val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) size = cursor.getLong(sizeIndex).takeIf { it >= 0 }
                }
            }
            val directory = File(activity.filesDir, "source-staging")
            check(directory.isDirectory || directory.mkdirs()) { "Cannot create private staging directory" }
            val available = StatFs(directory.path).availableBytes - SPACE_RESERVE
            if (size != null && size!! > available) throw IOException("Insufficient private staging space")
            val target = File(directory, "${UUID.randomUUID()}-$name")
            if (!target.createNewFile()) throw IOException("Staging name collision")
            staged = target
            activity.contentResolver.openInputStream(uri)?.use { input ->
                target.outputStream().use { output -> copyChunks(input, output, true) }
            } ?: throw IOException("Document provider did not open an input stream")
            if (cancelled.get()) throw IOException("Operation cancelled")
            return mapOf("path" to target.canonicalPath, "name" to name)
        } catch (error: Exception) {
            staged?.let { if (it.exists()) it.delete() }
            throw error
        }
    }

    private fun copyChunks(input: InputStream, output: OutputStream, budget: Boolean) {
        val buffer = ByteArray(64 * 1024)
        while (true) {
            if (cancelled.get() || Thread.currentThread().isInterrupted) throw IOException("Operation cancelled")
            val count = input.read(buffer)
            if (count < 0) break
            if (budget && StatFs(activity.filesDir.path).availableBytes < SPACE_RESERVE + count) {
                throw IOException("Insufficient private staging space")
            }
            output.write(buffer, 0, count)
        }
        output.flush()
    }

    private fun deleteExport(uri: Uri) {
        HermodTransferCoordinator.cleanupIo.execute {
            try {
                DocumentsContract.deleteDocument(activity.contentResolver, uri)
            } catch (error: Exception) {
                android.util.Log.w("HermodSAF", "Export cleanup failed", error)
            }
        }
    }

    companion object {
        private const val SPACE_RESERVE = 64L * 1024 * 1024
        internal fun safeName(raw: String): String {
            val clean = raw.replace(Regex("[\\p{Cntrl}/\\\\:*?\"<>|]"), "_").trim().trim('.')
                .take(48).trim().trim('.')
            return clean.ifBlank { "source.bin" }
        }
    }
}
