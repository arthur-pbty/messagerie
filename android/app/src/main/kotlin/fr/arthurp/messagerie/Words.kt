package fr.arthurp.messagerie

import android.content.res.Resources
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.Outcome
import java.text.BreakIterator
import java.text.NumberFormat
import java.util.Locale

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
    "message_gone" -> R.string.error_message_gone
    "file_too_large" -> R.string.error_file_too_large
    "invalid_file" -> R.string.error_invalid_file
    "file_gone" -> R.string.lost_file
    Recorder.BUSY -> R.string.microphone_busy
    "storage_full" -> R.string.error_storage_full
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
    "google" -> R.string.notify_failed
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
        val told = when (content.file.kind) {
            is FileKind.Image -> getString(R.string.message_image)
            is FileKind.Video -> getString(R.string.message_video)
            is FileKind.Voice -> getString(R.string.message_voice)
            is FileKind.Other -> content.file.name
        }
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

private const val KIB = 1_024.0

/** « 1,2 Mo » */
fun Resources.sizeOf(bytes: Long): String {
    val sizes = listOf(R.string.size_gib to KIB * KIB * KIB, R.string.size_mib to KIB * KIB, R.string.size_kib to KIB)
    // Juste en dessous, on lirait « 1 024 Ko ».
    val (unit, size) = sizes.find { (_, size) -> bytes >= size * 0.9995 }
        // Un téléphone réglé en anglais dirait « 0 octets ».
        ?: return getQuantityString(R.plurals.size_bytes, if (bytes < 2) 1 else 2, bytes.toInt())
    val value = bytes / size
    val digits = NumberFormat.getInstance(Locale.FRENCH).apply { maximumFractionDigits = if (value < 10) 1 else 0 }
    return getString(unit, digits.format(value))
}

/** Un emoji, et un seul. Le moteur vérifie aussi, à sa façon. */
fun isEmoji(text: String): Boolean {
    val letters = BreakIterator.getCharacterInstance().apply { setText(text) }
    letters.first()
    if (letters.next() != text.length) return false
    val drawn = setOf(Character.OTHER_SYMBOL, Character.MODIFIER_SYMBOL).map(Byte::toInt)
    // Un chiffre dans son carré, lui, n'est pas un symbole.
    return text.codePoints().anyMatch { Character.getType(it) in drawn || it == 0x20E3 }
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
