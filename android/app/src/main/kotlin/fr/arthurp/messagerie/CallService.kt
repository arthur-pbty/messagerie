package fr.arthurp.messagerie

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.annotation.RequiresApi
import fr.arthurp.messagerie.engine.CallNow
import fr.arthurp.messagerie.engine.Stage

/** Garde l'appel en vie quand la personne quitte l'app, et le montre à côté de l'heure. */
class CallService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val calls = (application as App).session.calls
        if (intent?.action == HANG_UP) calls.hangUp()
        if (intent?.action == DECLINE) calls.decline()
        val call = calls.now
        val wanted = call != null && (calls.running || calls.rings)
        // Demandé depuis l'arrière-plan, il doit se montrer, même si l'appel vient de finir.
        val promised = promised
        CallService.promised = false
        if (!wanted && !promised) {
            // Montrée sans ce service : il ne l'emporte pas en s'arrêtant.
            getSystemService(NotificationManager::class.java).cancel(ID)
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            val shown = if (call != null) notification(this, call, calls.name) else ending(this)
            if (Build.VERSION.SDK_INT >= 30) startForeground(ID, shown, types(call)) else startForeground(ID, shown)
            visible = true
        } catch (_: RuntimeException) {
            // Interdit depuis l'arrière-plan : l'appel dure tant qu'Android laisse vivre l'app.
            // Déjà montré, il le reste.
            if (!visible) stopSelf()
        }
        if (!wanted) stopSelf() else if (call.stage == Stage.RINGING) stayAwake() else sleep()
        return START_NOT_STICKY
    }

    private var awake: PowerManager.WakeLock? = null

    /** Écran éteint, le téléphone s'endormirait entre deux sonneries. */
    private fun stayAwake() {
        if (awake?.isHeld == true) return
        awake = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "messagerie:sonnerie").apply { acquire(LONGEST_RING) }
    }

    private fun sleep() {
        awake?.let { if (it.isHeld) it.release() }
        awake = null
    }

    override fun onDestroy() {
        visible = false
        sleep()
        super.onDestroy()
    }

    @RequiresApi(30)
    private fun types(call: CallNow?): Int {
        // Le micro ne s'ouvre qu'une fois l'appel accepté.
        if (call == null || call.stage == Stage.RINGING) return ServiceInfo.FOREGROUND_SERVICE_TYPE_PHONE_CALL
        var types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
        if (call.camera && checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
        return types
    }

    companion object {
        private const val ID = 1
        private const val CHANNEL = "calls"
        private const val RINGING = "ringing"
        private const val HANG_UP = "fr.arthurp.messagerie.HANG_UP"
        private const val DECLINE = "fr.arthurp.messagerie.DECLINE"

        /** Plus que ce que dure une sonnerie, en millisecondes. */
        private const val LONGEST_RING = 90_000L

        /** Android refuse cette notification-là sans le service. */
        private var visible = false

        /** Android attend que le service se montre : l'arrêter avant ferme l'app. */
        private var promised = false

        /** `false` si rien n'a pu être montré. */
        fun show(context: Context, call: CallNow, name: String): Boolean {
            val intent = Intent(context, CallService::class.java)
            if (call.stage != Stage.RINGING) {
                return try {
                    context.startService(intent) != null
                } catch (_: IllegalStateException) {
                    // En arrière-plan, sans appel montré : Android refuse.
                    false
                }
            }
            try {
                val started = context.startForegroundService(intent)
                promised = started != null
            } catch (_: IllegalStateException) {
                // Google n'a pas demandé à Android de nous laisser faire. La notification suffit
                // pour répondre.
                context.getSystemService(NotificationManager::class.java).notify(ID, notification(context, call, name, alone = true))
            }
            return true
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
            // Il s'arrêtera lui-même, une fois montré.
            if (!promised) {
                val _ = context.stopService(Intent(context, CallService::class.java))
            }
            context.getSystemService(NotificationManager::class.java).cancel(ID)
        }

        /** `alone` : sans service, rien ne garantit que l'app vivra assez pour la retirer. */
        private fun notification(context: Context, call: CallNow, name: String, alone: Boolean = false): Notification {
            val rings = call.stage == Stage.RINGING
            val manager = context.getSystemService(NotificationManager::class.java)
            val channel = if (rings) {
                // L'app sonne elle-même, avec le même air qu'à l'écran.
                NotificationChannel(RINGING, context.getString(R.string.ringing_channel), NotificationManager.IMPORTANCE_HIGH).apply {
                    setSound(null, null)
                    lockscreenVisibility = Notification.VISIBILITY_PUBLIC
                }
            } else NotificationChannel(CHANNEL, context.getString(R.string.call_channel), NotificationManager.IMPORTANCE_LOW)
            manager.createNotificationChannel(channel)
            // Dans l'app si elle est ouverte, sinon par-dessus l'écran verrouillé.
            val target = if (rings) Intent(context, CallActivity::class.java)
            else Intent(context, MainActivity::class.java).setAction(MainActivity.CALL)
            val open = PendingIntent.getActivity(context, 0, target, PendingIntent.FLAG_IMMUTABLE)
            val made = Notification.Builder(context, channel.id).setSmallIcon(R.drawable.call).setContentIntent(open)
                .setCategory(Notification.CATEGORY_CALL).setOngoing(true).setContentTitle(name)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
            if (rings) ringing(context, made, call, name, open) else ongoing(context, made, call, name)
            if (Build.VERSION.SDK_INT >= 31) {
                val _ = made.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            }
            if (alone) { val _ = made.setTimeoutAfter(RINGS_FOR) }
            return made.build()
        }

        private fun ringing(context: Context, made: Notification.Builder, call: CallNow, name: String, open: PendingIntent) {
            val answer = PendingIntent.getActivity(
                context, 0, Intent(context, CallActivity::class.java).setAction(CallActivity.ANSWER), PendingIntent.FLAG_IMMUTABLE,
            )
            val decline = order(context, DECLINE)
            val text = if (call.video) R.string.call_incoming_video else R.string.call_incoming
            val _ = made.setContentText(context.getString(text, name)).setFullScreenIntent(open, true)
            if (Build.VERSION.SDK_INT >= 31) {
                val _ = made.setStyle(Notification.CallStyle.forIncomingCall(person(name), decline, answer).setIsVideo(call.video))
            } else {
                val _ = made.addAction(action(context, R.string.call_decline, decline))
                    .addAction(action(context, R.string.call_answer, answer))
            }
        }

        private fun ongoing(context: Context, made: Notification.Builder, call: CallNow, name: String) {
            val since = call.since
            val hangUp = order(context, HANG_UP)
            val _ = made.setContentText(context.getString(R.string.call_ongoing))
                .setShowWhen(since != null).setUsesChronometer(since != null).setWhen(since ?: 0)
            if (Build.VERSION.SDK_INT >= 31) {
                val _ = made.setStyle(Notification.CallStyle.forOngoingCall(person(name), hangUp))
            } else {
                val _ = made.addAction(action(context, R.string.call_hang_up, hangUp))
            }
        }

        /** L'appel s'est arrêté avant d'être montré : elle ne reste qu'un instant. */
        private fun ending(context: Context): Notification {
            val channel = NotificationChannel(CHANNEL, context.getString(R.string.call_channel), NotificationManager.IMPORTANCE_LOW)
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
            return Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.call)
                .setContentTitle(context.getString(R.string.call_ended)).build()
        }

        private fun order(context: Context, action: String) = PendingIntent.getService(
            context, 0, Intent(context, CallService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE,
        )

        private fun action(context: Context, text: Int, intent: PendingIntent) =
            Notification.Action.Builder(Icon.createWithResource(context, R.drawable.call), context.getString(text), intent).build()
    }
}
