package fr.arthurp.messagerie

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Person
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.Build
import android.os.IBinder
import androidx.annotation.RequiresApi
import fr.arthurp.messagerie.engine.CallNow

/** Garde l'appel en vie quand la personne quitte l'app, et le montre à côté de l'heure. */
class CallService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val calls = (application as App).session.calls
        if (intent?.action == HANG_UP) calls.hangUp()
        val call = calls.now
        if (call == null || !calls.running) {
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            val shown = notification(this, call, calls.name)
            if (Build.VERSION.SDK_INT >= 30) startForeground(ID, shown, types(call)) else startForeground(ID, shown)
            visible = true
        } catch (_: RuntimeException) {
            // Interdit depuis l'arrière-plan : l'appel dure tant qu'Android laisse vivre l'app.
            // Déjà montré, il le reste.
            if (!visible) stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        visible = false
        super.onDestroy()
    }

    @RequiresApi(30)
    private fun types(call: CallNow): Int {
        var types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
        if (call.camera && checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
        return types
    }

    companion object {
        private const val ID = 1
        private const val CHANNEL = "calls"
        private const val HANG_UP = "fr.arthurp.messagerie.HANG_UP"

        /** Android refuse cette notification-là sans le service. */
        private var visible = false

        /** À appeler quand l'app est à l'écran, ou que l'appel est déjà montré. */
        fun show(context: Context) = try {
            val _ = context.startService(Intent(context, CallService::class.java))
        } catch (_: IllegalStateException) {
            // En arrière-plan, sans appel montré : Android refuse.
        }

        /** Change seulement ce qui est écrit. */
        fun update(context: Context, call: CallNow, name: String) {
            if (!visible) return
            // Sinon Android ne montre rien, sans gêner l'appel.
            if (Build.VERSION.SDK_INT >= 33 &&
                context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
            ) return
            context.getSystemService(NotificationManager::class.java).notify(ID, notification(context, call, name))
        }

        fun hide(context: Context) {
            val _ = context.stopService(Intent(context, CallService::class.java))
        }

        private fun notification(context: Context, call: CallNow, name: String): Notification {
            val channel = NotificationChannel(CHANNEL, context.getString(R.string.call_channel), NotificationManager.IMPORTANCE_LOW)
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
            val open = PendingIntent.getActivity(
                context, 0, Intent(context, MainActivity::class.java).setAction(MainActivity.CALL), PendingIntent.FLAG_IMMUTABLE,
            )
            val hangUp = PendingIntent.getService(
                context, 0, Intent(context, CallService::class.java).setAction(HANG_UP), PendingIntent.FLAG_IMMUTABLE,
            )
            val since = call.since
            val made = Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.call).setContentIntent(open)
                .setCategory(Notification.CATEGORY_CALL).setOngoing(true)
                .setContentTitle(name).setContentText(context.getString(R.string.call_ongoing))
                .setShowWhen(since != null).setUsesChronometer(since != null).setWhen(since ?: 0)
            if (Build.VERSION.SDK_INT >= 31) {
                val friend = Person.Builder().setName(name).setImportant(true).build()
                made.setStyle(Notification.CallStyle.forOngoingCall(friend, hangUp))
                    .setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            } else {
                val icon = Icon.createWithResource(context, R.drawable.call)
                made.addAction(Notification.Action.Builder(icon, context.getString(R.string.call_hang_up), hangUp).build())
            }
            return made.build()
        }
    }
}
