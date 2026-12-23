package com.feelliao.hermod.plugins

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.OpenableColumns
import androidx.core.content.ContextCompat
import app.tauri.Command
import app.tauri.PermissionCallback
import app.tauri.PermissionHelper
import app.tauri.Plugin
import app.tauri.PluginInvokeEvent
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Payload
import com.google.android.material.color.MaterialColors
import com.feelliao.hermod.plugins.TransferForegroundService
import java.io.File

/** SAF 请求码。 */
private const val REQUEST_OPEN_DOCUMENT = 4376
private const val REQUEST_OPEN_DOCUMENT_TREE = 4377

/**
 * Hermod Android 插件（GUI_IMPLEMENTATION_PLAN.md §4.3）：
 * - DynamicColors 读取完整 M3 color roles 并推送 `system-colors-changed`；
 * - SAF OpenDocument / OpenDocumentTree；选中 URI 复制到应用 cache；
 * - dataSync 前台服务与通知权限。
 */
class HermodPlugin(private val activity: Activity) : Plugin(activity) {
    private var pendingCallbackId: String? = null

    init {
        // 事件在 activity 生命周期（onResume）与 uiMode 变化时刷新；不轮询。
    }

    override fun load(webView: android.webkit.WebView) {
        super.load(webView)
        pushDynamicColors()
    }

    /** 读取 Material 3 dynamic color roles；mode 来自当前 uiMode。 */
    @Command
    fun getDynamicColors(@Payload args: Any?): android.content.res.Configuration {
        throw UnsupportedOperationException("use getDynamicColorsJson")
    }

    // 由于 Kotlin→JS 需要一个可序列化返回值，这里返回 JSON 字符串。
    @Command
    fun getDynamicColorsJson(@Payload args: Any?): String {
        val context = activity
        val configuration = context.resources.configuration
        val dark = (configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
            android.content.res.Configuration.UI_MODE_NIGHT_YES
        fun color(id: Int): String = String.format(
            "#%06X",
            MaterialColors.getColor(context, id, 0) and 0xFFFFFF,
        )
        val tokens = org.json.JSONObject().apply {
            put("accent", color(com.google.android.material.R.color.m3_sys_color_dynamic_light_primary.takeIf { !dark } ?: com.google.android.material.R.color.m3_sys_color_dynamic_dark_primary))
            put("background", color(
                com.google.android.material.R.color.m3_sys_color_dynamic_light_surface.takeIf { !dark }
                    ?: com.google.android.material.R.color.m3_sys_color_dynamic_dark_surface,
            ))
            put("foreground", color(
                com.google.android.material.R.color.m3_sys_color_dynamic_light_on_surface.takeIf { !dark }
                    ?: com.google.android.material.R.color.m3_sys_color_dynamic_dark_on_surface,
            ))
        }
        val payload = org.json.JSONObject()
            .put("mode", if (dark) "dark" else "light")
            .put("tokens", tokens)
        return payload.toString()
    }

    /** SAF：选择单个发送文件并复制到 cache，返回 displayName/size/cachePath。 */
    @Command
    fun pickSendFile(@Payload args: Any?): String {
        pendingCallbackId = "pickSendFile"
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        activity.startActivityForResult(intent, REQUEST_OPEN_DOCUMENT)
        // 结果通过 SAF_RESULT 事件回传（onActivityResult）。
        return org.json.JSONObject().put("pending", true).toString()
    }

    /** SAF：授权导出目录（OpenDocumentTree），返回 tree URI。 */
    @Command
    fun pickExportDirectory(@Payload args: Any?): String {
        pendingCallbackId = "pickExportDirectory"
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
        activity.startActivityForResult(intent, REQUEST_OPEN_DOCUMENT_TREE)
        return org.json.JSONObject().put("pending", true).toString()
    }

    /** 把已选 URI 复制到应用私有 cache，返回可 seek 的本地路径。 */
    @Command
    fun copyUriToCache(@Payload args: Map<String, Any?>): String {
        val uri = Uri.parse(args["uri"] as String)
        val resolver = activity.contentResolver
        val display = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val name = cursor.getString(0) ?: "file"
                val size = if (cursor.isNull(1)) -1L else cursor.getLong(1)
                name to size
            } else {
                "file" to -1L
            }
        } ?: ("file" to -1L)
        val cacheFile = File(activity.cacheDir, "send/${System.currentTimeMillis()}-${display.first}")
        cacheFile.parentFile?.mkdirs()
        resolver.openInputStream(uri)?.use { input ->
            cacheFile.outputStream().use { output -> input.copyTo(output) }
        } ?: throw IllegalStateException("cannot open $uri")
        val result = org.json.JSONObject().apply {
            put("displayName", display.first)
            put("size", if (display.second >= 0) display.second else cacheFile.length())
            put("cachePath", cacheFile.absolutePath)
        }
        return result.toString()
    }

    /** POST_NOTIFICATIONS 运行时权限（targetSdk 36 阶段仅此权限）。 */
    @Command
    fun requestNotificationsPermission(@Payload args: Any?): String {
        val granted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ContextCompat.checkSelfPermission(
                activity,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
        if (granted) {
            return org.json.JSONObject().put("granted", true).toString()
        }
        PermissionHelper().requestPermission(
            activity,
            arrayOf(Manifest.permission.POST_NOTIFICATIONS),
            object : PermissionCallback {
                override fun onGranted() {
                    emit(org.json.JSONObject().put("granted", true))
                }

                override fun onDenied() {
                    emit(org.json.JSONObject().put("granted", false))
                }
            },
        )
        return org.json.JSONObject().put("granted", false).toString()
    }

    @Command
    fun startTransferService(@Payload args: Map<String, Any?>): String {
        val intent = Intent(activity, TransferForegroundService::class.java).apply {
            putExtra(TransferForegroundService.EXTRA_TITLE, args["title"] as String? ?: "Hermod")
            putExtra(TransferForegroundService.EXTRA_BODY, args["body"] as String? ?: "")
            putExtra(TransferForegroundService.EXTRA_PROGRESS, (args["progressPercent"] as Number?)?.toInt() ?: 0)
        }
        androidx.core.content.ContextCompat.startForegroundService(activity, intent)
        return org.json.JSONObject().put("started", true).toString()
    }

    @Command
    fun updateTransferProgress(@Payload args: Map<String, Any?>): String {
        val body = args["body"] as String? ?: ""
        val progress = (args["progressPercent"] as Number?)?.toInt() ?: 0
        TransferForegroundService.update(activity, body, progress)
        return org.json.JSONObject().put("updated", true).toString()
    }

    @Command
    fun stopTransferService(@Payload args: Any?): String {
        activity.stopService(Intent(activity, TransferForegroundService::class.java))
        return org.json.JSONObject().put("stopped", true).toString()
    }

    /** Activity 结果路由：SAF 选择结果以 SAF_RESULT 事件回传前端。 */
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        val pending = pendingCallbackId ?: return false
        if (requestCode !in intArrayOf(REQUEST_OPEN_DOCUMENT, REQUEST_OPEN_DOCUMENT_TREE)) {
            return false
        }
        pendingCallbackId = null
        val payload = org.json.JSONObject().apply {
            put("kind", pending)
            if (resultCode == Activity.RESULT_OK && data?.data != null) {
                put("uri", data!!.data!!.toString())
                // 持久化目录授权（导出目标）。
                if (requestCode == REQUEST_OPEN_DOCUMENT_TREE) {
                    activity.contentResolver.takePersistableUriPermission(
                        data!!.data!!,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                    )
                }
            } else {
                put("cancelled", true)
            }
        }
        emit(payload)
        return true
    }

    /** 配置/uiMode 变化时重新推送颜色（不监听壁纸）。 */
    override fun onConfigurationChanged(newConfig: android.content.res.Configuration?) {
        super.onConfigurationChanged(newConfig)
        pushDynamicColors()
    }

    private fun pushDynamicColors() {
        try {
            val payload = org.json.JSONObject(getDynamicColorsJson(null))
            trigger("system-colors-changed", app.tauri.JSObject.fromJSONObject(payload))
        } catch (_: Exception) {
            // 颜色读取失败时保持上一次值；下次 onResume 再试。
        }
    }

    private fun emit(payload: org.json.JSONObject) {
        trigger("saf-result", app.tauri.JSObject.fromJSONObject(payload))
    }
}
