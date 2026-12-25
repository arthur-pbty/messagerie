package fr.arthurp.messagerie

import android.content.res.Resources
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.File
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.Outcome

/** Ce que veut dire « mauvais mot de passe » dépend de ce qu'on demandait. */
enum class Asked { Login, Recovery, Password, Other }

/** La phrase à montrer pour une erreur du noyau. */
fun messageFor(code: String, asked: Asked = Asked.Other): Int = when (code) {
    "invalid_name" -> R.string.error_invalid_name
    "password_too_short" -> R.string.error_password_too_short
    "password_too_long" -> R.string.error_password_too_long
    "password_too_common" -> R.string.error_password_too_common
    "password_only_name" -> R.string.error_password_only_name
    "invalid_account_id" -> R.string.error_invalid_account_id
    "invalid_recovery_code" -> R.string.error_invalid_recovery_code
    "invalid_message" -> R.string.error_invalid_message
    "expired_invitation" -> R.string.error_expired_invitation
    "own_invitation" -> R.string.error_own_invitation
    "already_friends" -> R.string.error_already_friends
    "not_friends" -> R.string.error_not_friends
    "invalid_credentials" -> when (asked) {
        Asked.Recovery -> R.string.error_credentials_recover
        Asked.Password -> R.string.error_credentials_password
        else -> R.string.error_credentials_login
    }
    "session_revoked" -> R.string.error_session_revoked
    "expired" -> R.string.error_expired
    "rate_limited" -> R.string.error_rate_limited
    "network" -> R.string.error_network
    "server" -> R.string.error_server
    "storage" -> R.string.error_storage
    else -> R.string.error_other
}

/** Un message en une ligne, pour le citer ou l'annoncer. */
fun Resources.summary(message: Message): String = when (val content = message.content) {
    is Content.Text -> message.text
    is Content.File -> {
        val told = getString(
            when (content.file) {
                File.IMAGE -> R.string.message_image
                File.VIDEO -> R.string.message_video
                File.VOICE -> R.string.message_voice
                File.OTHER -> R.string.message_file
            },
        )
        if (message.text.isEmpty()) told else getString(R.string.message_file_told, told, message.text)
    }
    is Content.Call -> call(content, message.fromMe)
    is Content.Timer -> content.lasts?.let { getString(R.string.message_timer, durationOf(it.toInt())) }
        ?: getString(R.string.message_no_timer)
    is Content.Deleted -> getString(R.string.message_deleted)
    is Content.Unknown -> getString(R.string.message_unknown)
    is Content.Unreadable -> getString(R.string.message_unreadable)
}

/** « Appel, 12 min ». Celui qui a appelé n'apprend pas qu'on a refusé. */
private fun Resources.call(call: Content.Call, fromMe: Boolean): String {
    val outcome = call.outcome
    val video = call.video
    if (outcome is Outcome.Answered) {
        val length = lengthOf(outcome.seconds.toInt())
        return getString(if (video) R.string.video_answered else R.string.call_answered, length)
    }
    return getString(
        when {
            fromMe -> R.string.call_no_answer
            outcome is Outcome.Declined -> if (video) R.string.video_declined else R.string.call_declined
            else -> if (video) R.string.video_missed else R.string.call_missed
        },
    )
}

/** « 45 s », « 12 min », « 1 h 05 » */
fun lengthOf(seconds: Int): String {
    val minutes = seconds / 60
    return when {
        seconds < 60 -> "$seconds\u00A0s"
        minutes < 60 -> "$minutes\u00A0min"
        else -> "${minutes / 60}\u00A0h\u00A0${(minutes % 60).toString().padStart(2, '0')}"
    }
}

/** « 7 jours », « 1 heure » */
fun Resources.durationOf(seconds: Int): String {
    val (unit, words) = listOf(
        DAY to R.plurals.lasts_days,
        HOUR to R.plurals.lasts_hours,
        MINUTE to R.plurals.lasts_minutes,
        1 to R.plurals.lasts_seconds,
    ).first { (unit) -> seconds % unit == 0 }
    return getQuantityString(words, seconds / unit, seconds / unit)
}

/** Depuis quand un appareil n'a pas servi. Les deux dates sont en secondes depuis 1970. */
fun Resources.lastSeen(at: Long, now: Long): String {
    val elapsed = (now - at).toInt()
    if (elapsed < 5 * MINUTE) return getString(R.string.seen_now)
    if (elapsed in DAY..<2 * DAY) return getString(R.string.seen, getString(R.string.yesterday))
    val (unit, words) = listOf(
        365 * DAY to R.plurals.ago_years,
        30 * DAY to R.plurals.ago_months,
        DAY to R.plurals.ago_days,
        HOUR to R.plurals.ago_hours,
        MINUTE to R.plurals.ago_minutes,
    ).first { (unit) -> elapsed >= unit }
    return getString(R.string.seen, getQuantityString(words, elapsed / unit, elapsed / unit))
}

/** Le temps qui reste à un lien. */
fun Resources.remaining(seconds: Int): String {
    val (minutes, rest) = seconds / MINUTE to seconds % MINUTE
    return when {
        minutes == 0 -> getString(R.string.remaining_seconds, rest)
        rest == 0 -> getString(R.string.remaining_minutes, minutes)
        else -> getString(R.string.remaining_both, minutes, rest)
    }
}

private const val MINUTE = 60
private const val HOUR = 60 * MINUTE
private const val DAY = 24 * HOUR
