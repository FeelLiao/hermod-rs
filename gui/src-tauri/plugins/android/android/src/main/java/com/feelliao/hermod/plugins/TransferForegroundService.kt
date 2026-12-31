package com.feelliao.hermod.plugins

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import androidx.core.app.NotificationCompat
import android.app.PendingIntent
import android.text.format.Formatter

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
            if (active == id && id >= 0) {
                startForeground(NOTICE, notice(this, id), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
                visible = id
            } else if (active < 0) stopSelf(startId)
        }
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        synchronized(guard) {
            cancelled = active
            visible = -1L
            stopSelf()
        }
    }

    companion object {
        private const val CANCEL = "hermod.cancel"
        private const val CHANNEL = "hermod_transfer"
        private const val NOTICE = 0x4E4D
        private val guard = Any()
        private var newest = -1L
        private var active = -1L
        private var visible = -1L
        private var cancelled = -1L
        private var percent = -1
        private var body = ""
        private var title = ""

        private fun notice(ctx: Context, id: Long): Notification {
            val cancel = PendingIntent.getService(ctx, id.toInt(),
                Intent(ctx, TransferForegroundService::class.java).setAction(CANCEL).putExtra("id",id),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            val builder = NotificationCompat.Builder(ctx, CHANNEL)
                .setSmallIcon(R.drawable.ic_stat_hermod)
                .setContentTitle(title).setContentText(body).setOngoing(true)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .setOnlyAlertOnce(true).setProgress(100, percent.coerceIn(0,100), percent < 0)
                .addAction(0, ctx.getString(android.R.string.cancel), cancel)
            ctx.packageManager.getLaunchIntentForPackage(ctx.packageName)?.let {
                builder.setContentIntent(PendingIntent.getActivity(ctx,0,it,PendingIntent.FLAG_IMMUTABLE))
            }
            return builder.build()
        }

        fun control(ctx: Context, id: Long, action: String, bytes: Long, rate: Long, progress: Int, sending: Boolean): Boolean = synchronized(guard) {
            val intent = Intent(ctx,TransferForegroundService::class.java)
            if (action == "start" && id > newest) {
                val zh = ctx.resources.configuration.locales[0].language == "zh"
                title = "Hermod · " + if (sending) (if (zh) "发送" else "Sending") else (if (zh) "接收" else "Receiving")
                body = if (zh) "等待连接" else "Waiting for connection"
                percent = -1
                ctx.startForegroundService(intent.putExtra("id",id))
                active = id
                newest = id
            } else if (id == active && action == "stop") {
                active = -1L
                visible = -1L
                ctx.stopService(intent)
            } else if (id == active && action == "update" && visible == id && bytes > 0) {
                percent = progress
                body = Formatter.formatShortFileSize(ctx,bytes) + " · " + Formatter.formatShortFileSize(ctx,rate) + "/s"
                ctx.getSystemService(NotificationManager::class.java).notify(NOTICE, notice(ctx,id))
            }
            cancelled == id
        }
    }
}
