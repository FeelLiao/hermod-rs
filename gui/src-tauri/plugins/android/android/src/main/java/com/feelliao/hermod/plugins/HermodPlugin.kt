package com.feelliao.hermod.plugins

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.webkit.WebView
import java.util.concurrent.ArrayBlockingQueue
import android.os.Build
import android.os.CancellationSignal
import android.provider.DocumentsContract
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
import java.util.concurrent.Executors
import kotlin.concurrent.thread
import org.json.JSONArray

private const val NOTIFY = "notifyTransfer"
private val readers = Executors.newFixedThreadPool(3)
private const val LAN = "localNetwork"
// Reuse one worker across archive members, including large trees of small documents.
private val documents = Executors.newSingleThreadExecutor { Thread(it, "hermod-saf") }

/** All file I/O runs off the activity thread. Only user-granted content URIs are opened. */
@TauriPlugin(permissions = [Permission(alias = NOTIFY, strings = ["android.permission.POST_NOTIFICATIONS"]), Permission(alias = LAN, strings = ["android.permission.ACCESS_LOCAL_NETWORK"])])
class HermodPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun localNetwork(invoke: Invoke) {
        // Tauri remembers a denial as DENIED or PROMPT_WITH_RATIONALE. Only prompt once.
        if (Build.VERSION.SDK_INT >= 37 && getPermissionState(LAN) == PermissionState.PROMPT) {
            requestPermissionForAlias(LAN, invoke, "onLocalNetwork")
        } else {
            onLocalNetwork(invoke)
        }
    }

    @PermissionCallback
    fun onLocalNetwork(invoke: Invoke) {
        if (getPermissionState(NOTIFY) == PermissionState.PROMPT) {
            requestPermissionForAlias(NOTIFY, invoke, "onNotifications")
        } else onNotifications(invoke)
    }

    @PermissionCallback
    fun onNotifications(invoke: Invoke) {
        val granted = Build.VERSION.SDK_INT < 37 || getPermissionState(LAN) == PermissionState.GRANTED
        invoke.resolve(JSObject().put("granted", granted))
    }

    @Command
    fun getPlatformId(invoke: Invoke) {
        val id = runCatching {
            android.provider.Settings.Secure.getString(
                activity.contentResolver, android.provider.Settings.Secure.ANDROID_ID
            )
        }.getOrNull()
        invoke.resolve(JSObject().put("value", id))
    }

    @Command
    fun getDynamicColors(invoke: Invoke) {
        val context = invoke.activity ?: activity
        val dark = (context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
            Configuration.UI_MODE_NIGHT_YES
        fun palette(isDark: Boolean): JSObject {
        fun role(light: Int, night: Int) = "#%06X".format(context.getColor(if (isDark) night else light) and 0xffffff)
        // Android 14+ exposes wallpaper-aware Material color roles directly in android.R.color.
        return JSObject().apply {
            put("secondaryContainer", role(android.R.color.system_secondary_container_light, android.R.color.system_secondary_container_dark))
            put("onSecondaryContainer", role(android.R.color.system_on_secondary_container_light, android.R.color.system_on_secondary_container_dark))
            put("error", role(android.R.color.system_error_light, android.R.color.system_error_dark))
            put("primary", role(android.R.color.system_primary_light, android.R.color.system_primary_dark))
            put("onPrimary", role(android.R.color.system_on_primary_light, android.R.color.system_on_primary_dark))
            put("primaryContainer", role(android.R.color.system_primary_container_light, android.R.color.system_primary_container_dark))
            put("onPrimaryContainer", role(android.R.color.system_on_primary_container_light, android.R.color.system_on_primary_container_dark))
            put("surface", role(android.R.color.system_surface_light, android.R.color.system_surface_dark))
            put("onSurface", role(android.R.color.system_on_surface_light, android.R.color.system_on_surface_dark))
            put("surfaceContainer", role(android.R.color.system_surface_container_light, android.R.color.system_surface_container_dark))
            put("surfaceContainerHigh", role(android.R.color.system_surface_container_high_light, android.R.color.system_surface_container_high_dark))
            put("onSurfaceVariant", role(android.R.color.system_on_surface_variant_light, android.R.color.system_on_surface_variant_dark))
            put("outlineVariant", role(android.R.color.system_outline_variant_light, android.R.color.system_outline_variant_dark))
        }
        }
        val light = palette(false)
        val night = palette(true)
        invoke.resolve(JSObject().put("mode", if (dark) "dark" else "light")
            .put("light", light).put("dark", night).put("tokens", if (dark) night else light))
    }

    private fun launch(invoke: Invoke, intent: Intent, callback: String) {
        try {
            startActivityForResult(invoke, intent, callback)
        } catch (error: Exception) {
            invoke.reject("Unable to open document picker: ${error.javaClass.simpleName}")
        }
    }

    private fun selectedUri(invoke: Invoke, result: ActivityResult): Uri? {
        if (result.resultCode == Activity.RESULT_CANCELED) {
            invoke.resolve(JSObject())
            return null
        }
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null || uri.scheme != "content") {
            invoke.reject("Invalid document picker result")
            return null
        }
        return uri
    }

    private val selections = SendSelections(activity.applicationContext)
    private val shares = ArrayBlockingQueue<Intent>(16)
    private var view: WebView? = null

    override fun load(webView: WebView) {
        view = webView
        captureShare(activity.intent)
    }

    override fun onNewIntent(intent: Intent) {
        captureShare(intent)
    }

    private fun captureShare(intent: Intent?) {
        if (intent == null || (intent.action != Intent.ACTION_SEND &&
                intent.action != Intent.ACTION_SEND_MULTIPLE)) return
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        // Never inject data into JS. Only wake the page, which also drains on bootstrap.
        if (!shares.offer(Intent(intent))) {
            android.widget.Toast.makeText(activity, R.string.share_queue_full, android.widget.Toast.LENGTH_LONG).show()
        }
        intent.action = null
        view?.let { webView -> webView.post {
            webView.evaluateJavascript("window.dispatchEvent(new Event('hermod-share-ready'))", null)
        } }
    }

    @Command
    fun takeShare(invoke: Invoke) {
        background(invoke, "read shared items") {
            val intent = shares.poll() ?: return@background JSObject()
            val paths = try {
                sharedPaths(intent)
            } catch (_: Exception) {
                // Mark the batch as consumed so a bad share does not block the next one.
                return@background JSObject().put("unreadable", true)
            }
            JSObject().put("paths", JSONArray(paths))
        }
    }

    private fun sharedPaths(intent: Intent): List<String> {
        val uris = linkedSetOf<Uri>()
        if (intent.hasExtra(Intent.EXTRA_STREAM)) {
            if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
                val batch = requireNotNull(intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java))
                require(batch.isNotEmpty())
                uris.addAll(batch)
            } else {
                uris.add(requireNotNull(intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)))
            }
        }
        // Many providers mirror EXTRA_STREAM in ClipData. Preserve the first occurrence.
        intent.clipData?.let { clip ->
            repeat(clip.itemCount) { clip.getItemAt(it).uri?.let(uris::add) }
        }
        if (uris.isEmpty()) intent.data?.takeIf { it.scheme == "content" }?.let(uris::add)
        return if (uris.isNotEmpty()) {
            require(uris.size <= 1000 && uris.all {
                it.scheme == "content" && !it.authority.isNullOrBlank() &&
                    it.authority?.substringAfterLast('@') != activity.packageName + ".fileprovider"
            })
            selections.select(uris.toList(), false, shared = true)
        } else {
            require(intent.action == Intent.ACTION_SEND && intent.type?.startsWith("text/") == true)
            val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)
                ?: intent.clipData?.takeIf { it.itemCount == 1 }?.getItemAt(0)?.text
            listOf(selections.selectText(requireNotNull(text).toString()))
        }
    }

    private val copyGuard = Any()
    private var preparing: Pair<Long, CancellationSignal>? = null
    private var cancelledThrough = -1L

    private fun background(invoke: Invoke, operation: String, task: () -> JSObject?) {
        documents.execute {
            try {
                val result = task()
                if (result == null) invoke.resolve() else invoke.resolve(result)
            } catch (error: FolderExport.CleanupIncomplete) {
                invoke.reject("Export incomplete. Check folder ${error.folder} for remaining files.")
            } catch (error: Exception) {
                invoke.reject("Cannot $operation: ${error.javaClass.simpleName}")
            }
        }
    }

    @Command
    fun pickSendFiles(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
        launch(invoke, intent, "onSendFiles")
    }

    @ActivityCallback
    fun onSendFiles(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_CANCELED) return invoke.resolve(JSObject())
        background(invoke, "select documents") {
            require(result.resultCode == Activity.RESULT_OK)
            val data = checkNotNull(result.data)
            val uris = linkedSetOf<Uri>()
            data.data?.let(uris::add)
            data.clipData?.let { clip ->
                repeat(clip.itemCount) { uris.add(checkNotNull(clip.getItemAt(it).uri)) }
            }
            JSObject().put("paths", JSONArray(selections.select(uris.toList(), false)))
        }
    }

    @Command
    fun pickSendFolder(invoke: Invoke) {
        launch(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), "onSendFolder")
    }

    @ActivityCallback
    fun onSendFolder(invoke: Invoke, result: ActivityResult) {
        val uri = selectedUri(invoke, result) ?: return
        background(invoke, "select folder") {
            JSObject().put("value", selections.select(listOf(uri), true).single())
        }
    }

    @Command
    fun listSendDirectory(invoke: Invoke) {
        background(invoke, "list selected folder") {
            val entries = selections.listDirectory(File(invoke.getArgs().getString("path")))
            val children = JSONArray()
            for ((name, directory) in entries) children.put(JSONArray().put(name).put(directory))
            JSObject().put("children", children)
        }
    }

    @Command
    fun openSendFiles(invoke: Invoke) {
        background(invoke, "read documents") {
            val paths = invoke.getArgs().getJSONArray("paths")
            require(paths.length() in 1..16)
            val batch = (0 until paths.length()).map { selections.opener(File(paths.getString(it))) }
            val tasks = batch.map { open -> readers.submit(java.util.concurrent.Callable { runCatching { open() } }) }
            // Join all opens, even on a partial failure, and close every owned FD.
            val results = tasks.map { it.get() }
            try {
                val items = results.map { it.getOrThrow() }
                val descriptors = JSONArray()
                for ((size, descriptor) in items) descriptors.put(JSONArray().put(size).put(descriptor.detachFd()))
                JSObject().put("files", descriptors)
            } finally {
                results.forEach { result -> result.getOrNull()?.second?.close() }
            }
        }
    }

    @Command
    fun networkInfo(invoke: Invoke) {
        val cm = activity.getSystemService(android.net.ConnectivityManager::class.java)
        val network = cm.activeNetwork
        val caps = cm.getNetworkCapabilities(network)
        val kind = when {
            caps == null -> "offline"
            caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_VPN) -> "vpn"
            caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_CELLULAR) -> "mobile"
            else -> "other"
        }
        val ips = cm.getLinkProperties(network)?.linkAddresses.orEmpty().map { it.address }
            .filterNot { it.isLoopbackAddress || it.isLinkLocalAddress || it.isAnyLocalAddress }
            .mapNotNull { it.hostAddress }.distinct()
        invoke.resolve(JSObject().put("kind",kind).put("addresses",JSONArray(ips)))
    }

    @Command
    fun transferService(invoke: Invoke) {
        val a = invoke.getArgs()
        val id = a.getLong("id")
        try {
            val status = TransferForegroundService.control(invoke.activity ?: activity, id, a.getString("action"),
                a.optLong("bytes"), a.optLong("speed"), a.optInt("percent",-1), a.optBoolean("sending"), a.optString("stage"))
            invoke.resolve(JSObject().put("status", status))
        } catch (e: Exception) {
            invoke.reject("Foreground transfer unavailable: " + e.javaClass.simpleName)
        }
    }

    @Command
    fun ensureSingleFile(invoke: Invoke) {
        background(invoke, "prepare selected document") {
            val args = invoke.getArgs()
            val id = args.getLong("id")
            val signal = CancellationSignal()
            synchronized(copyGuard) {
                check(id > cancelledThrough)
                preparing = id to signal
            }
            try {
                selections.ensureSingle(File(args.getString("path")), signal)
            } finally {
                synchronized(copyGuard) { preparing = null }
            }
            null
        }
    }

    @Command
    fun cancelSingleFile(invoke: Invoke) {
        val id = invoke.getArgs().getLong("id")
        val signal = synchronized(copyGuard) {
            cancelledThrough = maxOf(cancelledThrough, id)
            preparing?.takeIf { it.first == id }?.second
        }
        // The serial SAF worker may be blocked opening a cloud-backed document.
        if (signal != null) readers.execute { signal.cancel() }
        invoke.resolve()
    }

    @Command
    fun validateSendRoot(invoke: Invoke) {
        background(invoke, "check selected document") {
            selections.validateRoot(File(invoke.getArgs().getString("path")))
            null
        }
    }

    @Command
    fun cleanupSelection(invoke: Invoke) {
        background(invoke, "clear selection") {
            val args = invoke.getArgs()
            val array = args.getJSONArray("paths")
            selections.cleanup(List(array.length()) { array.getString(it) }, args.optBoolean("retry", false))
            null
        }
    }

    @Command
    fun pickExportDirectory(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
        )
        launch(invoke, intent, "onExportDirectory")
    }

    @ActivityCallback
    fun onExportDirectory(invoke: Invoke, result: ActivityResult) {
        val uri = selectedUri(invoke, result) ?: return
        try {
            val flags = (result.data?.flags ?: 0) and
                (Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            require(DocumentsContract.isTreeUri(uri) && (flags and Intent.FLAG_GRANT_WRITE_URI_PERMISSION) != 0)
            activity.contentResolver.takePersistableUriPermission(uri, flags)
            invoke.resolve(JSObject().put("value", uri.toString()))
        } catch (error: Exception) {
            invoke.reject("Cannot retain access to folder: ${error.javaClass.simpleName}")
        }
    }

    @Command
    fun exportFolder(invoke: Invoke) {
        val tree = invoke.getArgs().getString("tree", null)?.let { Uri.parse(it) }
        if (tree != null && DocumentsContract.isTreeUri(tree) &&
            activity.contentResolver.persistedUriPermissions.any {
                it.uri == tree && it.isReadPermission && it.isWritePermission
            }) {
            exportToTree(invoke, tree)
        } else {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
            launch(invoke, intent, "onExportFolder")
        }
    }

    @ActivityCallback
    fun onExportFolder(invoke: Invoke, result: ActivityResult) {
        val tree = selectedUri(invoke, result) ?: return
        exportToTree(invoke, tree)
    }

    private fun exportToTree(invoke: Invoke, tree: Uri) {
        background(invoke, "export folder") {
            val root = File(invoke.getArgs().getString("root"))
            val created = FolderExport(activity).write(root, tree)
            JSObject().put("value", created.toString())
        }
    }

    @Command
    fun exportInboxItem(invoke: Invoke) {
        val args = invoke.getArgs()
        val name = args.getString("name")
        if (!validName(name)) {
            invoke.reject("Invalid inbox name")
            return
        }
        val tree = args.getString("tree", null)?.let { Uri.parse(it) }
        val resolver = activity.contentResolver
        if (tree != null && DocumentsContract.isTreeUri(tree) &&
            resolver.persistedUriPermissions.any { it.uri == tree && it.isWritePermission }) {
            copyToDocument(invoke, tree, true)
        } else {
            val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "application/octet-stream"
                putExtra(Intent.EXTRA_TITLE, name)
            }
            launch(invoke, intent, "onExportDocument")
        }
    }

    @ActivityCallback
    fun onExportDocument(invoke: Invoke, result: ActivityResult) {
        val uri = selectedUri(invoke, result) ?: return
        copyToDocument(invoke, uri, false)
    }

    private fun copyToDocument(invoke: Invoke, uri: Uri, tree: Boolean) {
        thread(name = "hermod-export") {
            val resolver = activity.contentResolver
            var created: Uri? = null
            try {
                val name = invoke.getArgs().getString("name")
                val inbox = File(activity.dataDir, "inbox").canonicalFile
                val source = File(inbox, name).canonicalFile
                require(source.parentFile == inbox && source.isFile && name != "inbox.json")
                val destination = if (tree) {
                    val parent = DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri))
                    checkNotNull(DocumentsContract.createDocument(resolver, parent, "application/octet-stream", name))
                        .also { created = it }
                } else uri
                source.inputStream().use { input ->
                    checkNotNull(resolver.openOutputStream(destination, "w")).use { output -> input.copyTo(output) }
                }
                invoke.resolve(JSObject().put("value", destination.toString()))
            } catch (error: Exception) {
                created?.let { runCatching { DocumentsContract.deleteDocument(resolver, it) } }
                invoke.reject("Cannot export document: ${error.javaClass.simpleName}")
            }
        }
    }
}
