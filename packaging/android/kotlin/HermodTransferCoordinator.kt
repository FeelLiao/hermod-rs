package org.hermod.transfer

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

/** Process-wide coordinator for Android foreground transfer service and staging pins. */
object HermodTransferCoordinator {
    val cleanupIo = Executors.newSingleThreadExecutor()
    val exportSources = ConcurrentHashMap.newKeySet<String>()

    private val main = Handler(Looper.getMainLooper())
    private var transferId: String? = null
    private var ready: ((Boolean) -> Unit)? = null
    private var stopping = false
    private var service: TransferService? = null
    private val stopWaiters = mutableListOf<(Boolean) -> Unit>()

    private val readyDeadline = Runnable {
        ready?.let { callback ->
            ready = null
            callback(false)
            stopTransfer(null, transferId, "start_timeout")
        }
    }

    fun startTransfer(context: Context, id: String, callback: (Boolean) -> Unit) {
        val appContext = context.applicationContext
        main.post {
            check(transferId == null) { "A transfer service is active or stopping" }
            transferId = id
            ready = callback
            stopping = false
            main.postDelayed(readyDeadline, 10_000)
            try {
                appContext.startForegroundService(
                    Intent(appContext, TransferService::class.java).putExtra("operationId", id)
                )
            } catch (error: Exception) {
                main.removeCallbacks(readyDeadline)
                transferId = null
                ready = null
                callback(false)
            }
        }
    }

    fun serviceReady(host: TransferService, id: String): Boolean {
        if (transferId != id || stopping) return false
        service = host
        main.removeCallbacks(readyDeadline)
        val callback = ready
        ready = null
        callback?.invoke(true)
        return true
    }

    fun stopTransfer(context: Context?, id: String?, reason: String, onDone: ((Boolean) -> Unit)? = null) {
        main.post {
            if (id == null || transferId != id) {
                onDone?.invoke(false)
                return@post
            }
            if (onDone != null) stopWaiters.add(onDone)
            if (!stopping) {
                stopping = true
                main.removeCallbacks(readyDeadline)
                val callback = ready
                ready = null
                callback?.invoke(false)
                service?.finish(reason)
            }
        }
    }

    fun serviceStopped(host: TransferService, id: String?, reason: String) {
        main.post {
            if (id == null || transferId != id || (service != null && service !== host)) return@post
            main.removeCallbacks(readyDeadline)
            val callback = ready
            ready = null
            transferId = null
            service = null
            stopping = false
            callback?.invoke(false)
            val waiters = stopWaiters.toList()
            stopWaiters.clear()
            waiters.forEach { it(true) }
        }
    }
}
