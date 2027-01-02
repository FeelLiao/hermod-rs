package com.feelliao.hermod.plugins

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.text.format.Formatter
import androidx.core.app.NotificationCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner

/** Each notification controls only the generation that created it. */
class TransferForegroundService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val id = intent?.getLongExtra("id", -1) ?: -1
        synchronized(guard) {
            if (intent?.action == CANCEL) {
                if (id == active) cancelled = id
                if (active < 0) stopSelf(startId)
                return START_NOT_STICKY
            }
            getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, "Hermod", NotificationManager.IMPORTANCE_LOW)
            )
            if (starting == id && id >= 0) {
                starting = -1L
                startForeground(NOTICE, notice(this, id), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
                if (active == id) {
                    visible = id
                } else {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelf(startId)
                }
            } else if (active < 0) stopSelf(startId)
        }
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        synchronized(guard) {
            if (active == visible && active != cancelled) interrupted = active
            visible = -1L
            stopSelf()
        }
    }

    companion object {
        private const val CANCEL = "hermod.cancel"
        private const val CHANNEL = "hermod_transfer"
        private const val NOTICE = 0x4E4D
        private const val COMPLETE_CHANNEL = "hermod_transfer_complete"
        private const val COMPLETE_NOTICE = 0x4E4E
        private val guard = Any()
        private var newest = -1L
        private var starting = -1L
        private var active = -1L
        private var visible = -1L
        private var cancelled = -1L
        private var interrupted = -1L
        private var percent = -1
        private var body = ""
        private var title = ""

        private fun builder(ctx: Context, channel: String): NotificationCompat.Builder {
            val builder = NotificationCompat.Builder(ctx, channel)
                .setSmallIcon(R.drawable.ic_stat_hermod)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            ctx.packageManager.getLaunchIntentForPackage(ctx.packageName)?.let {
                builder.setContentIntent(PendingIntent.getActivity(ctx, 0, it, PendingIntent.FLAG_IMMUTABLE))
            }
            return builder
        }

        private fun notice(ctx: Context, id: Long): Notification {
            val cancel = PendingIntent.getService(ctx, id.toInt(),
                Intent(ctx, TransferForegroundService::class.java).setAction(CANCEL).putExtra("id",id),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            return builder(ctx, CHANNEL)
                .setContentTitle(title).setContentText(body).setOngoing(true)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .setOnlyAlertOnce(true).setProgress(100, percent.coerceIn(0,100), percent < 0)
                .addAction(0, ctx.getString(android.R.string.cancel), cancel)
                .build()
        }

        private fun completed(ctx: Activity, sending: Boolean) {
            // The visible transfer card already gives immediate completion feedback.
            val resumed = (ctx as? LifecycleOwner)?.lifecycle?.currentState
                ?.isAtLeast(Lifecycle.State.RESUMED) ?: ctx.hasWindowFocus()
            if (resumed || ctx.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
            val manager = ctx.getSystemService(NotificationManager::class.java)
            if (!manager.areNotificationsEnabled()) return
            manager.createNotificationChannel(NotificationChannel(
                COMPLETE_CHANNEL, ctx.getString(R.string.hermod_transfer_complete), NotificationManager.IMPORTANCE_DEFAULT
            ))
            val notification = builder(ctx, COMPLETE_CHANNEL)
                .setContentTitle(ctx.getString(if (sending) R.string.hermod_sent else R.string.hermod_received))
                .setContentText(ctx.getString(if (sending) R.string.hermod_verified else R.string.hermod_saved))
                .setAutoCancel(true)
                .build()
            // Use a different ID so stopping the foreground service cannot remove this result.
            manager.notify(COMPLETE_NOTICE, notification)
        }

        fun control(ctx: Activity, id: Long, action: String, bytes: Long, rate: Long, progress: Int, sending: Boolean, stage: String): String = synchronized(guard) {
            val intent = Intent(ctx,TransferForegroundService::class.java)
            if (action == "start" && id > newest) {
                val zh = ctx.resources.configuration.locales[0].language == "zh"
                title = "Hermod · " + if (sending) (if (zh) "发送" else "Sending") else (if (zh) "接收" else "Receiving")
                body = if (zh) "等待连接" else "Waiting for connection"
                percent = -1
                // A background launch can be declined. Still accept this generation's final result.
                active = id
                newest = id
                ctx.startForegroundService(intent.putExtra("id", id))
                starting = id
            } else if (id == active && (action == "stop" || action == "complete")) {
                active = -1L
                visible = -1L
                // A very short job can finish before Android delivers onStartCommand.
                // Let that callback fulfill the foreground contract before stopping.
                if (starting != id) ctx.stopService(intent)
                if (action == "complete" && id != cancelled && id != interrupted) completed(ctx, sending)
            } else if (id == active && action == "update" && visible == id) {
                val zh = ctx.resources.configuration.locales[0].language == "zh"
                val label = when {
                    bytes > 0 -> Formatter.formatShortFileSize(ctx,bytes) + " · " + Formatter.formatShortFileSize(ctx,rate) + "/s"
                    stage == "waiting" -> if (zh) "等待对方" else "Waiting for peer"
                    stage == "reconnecting" -> if (zh) "重新连接" else "Reconnecting"
                    stage == "authenticating" -> if (zh) "验证对方身份" else "Verifying peer"
                    stage == "direct" -> if (zh) "建立直连" else "Connecting directly"
                    else -> if (zh) "等待连接" else "Waiting for connection"
                }
                if (label != body || bytes > 0 && progress != percent) {
                    percent = if (bytes > 0) progress else -1
                    body = label
                    ctx.getSystemService(NotificationManager::class.java).notify(NOTICE, notice(ctx,id))
                }
            }
            when (id) {
                interrupted -> "interrupted"
                cancelled -> "cancelled"
                else -> "running"
            }
        }
    }
}
