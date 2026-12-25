package fr.arthurp.messagerie

import android.content.res.Resources
import java.time.Instant
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

private fun format(pattern: String) = DateTimeFormatter.ofPattern(pattern, Locale.FRENCH)

private val time = format("HH:mm")
private val weekday = format("EEEE")
private val thisYear = format("EEEE d MMMM")
private val anotherYear = format("EEEE d MMMM yyyy")
private val longAgo = format("d MMMM yyyy")
private val thisYearShort = format("d MMM")
private val longAgoShort = format("dd/MM/yyyy")

private fun Long.here(): ZonedDateTime = Instant.ofEpochSecond(this).atZone(ZoneId.systemDefault())

/** Compte les minuits, pas les heures : hier soir n'est pas aujourd'hui. */
private fun days(from: LocalDate, to: LocalDate) = ChronoUnit.DAYS.between(from, to)

/** « 14:05 » */
fun timeOf(at: Long): String = time.format(at.here())

/** Les mots qui dépendent de la langue, pour deux jours. */
class NearDays(val today: String, val yesterday: String)

/** Le jour d'un message, en titre dans la discussion. */
fun dayOf(at: Long, now: Long, near: NearDays): String {
    val (then, today) = at.here() to now.here()
    val days = days(then.toLocalDate(), today.toLocalDate())
    return when {
        days <= 0 -> near.today
        days == 1L -> near.yesterday
        days < 7 -> weekday.format(then).capitalized()
        then.year == today.year -> thisYear.format(then).capitalized()
        else -> longAgo.format(then)
    }
}

/** La même chose en quelques lettres, pour la liste. */
fun shortDate(at: Long, now: Long, yesterday: String): String {
    val (then, today) = at.here() to now.here()
    val days = days(then.toLocalDate(), today.toLocalDate())
    return when {
        days <= 0 -> time.format(then)
        days == 1L -> yesterday
        days < 7 -> weekday.format(then)
        then.year == today.year -> thisYearShort.format(then)
        else -> longAgoShort.format(then)
    }
}

/** « demain à 8:00 », « le lundi 28 décembre à 8:00 » */
fun Resources.momentOf(at: Long, now: Long): String {
    val (then, today) = at.here() to now.here()
    val day = when (days(today.toLocalDate(), then.toLocalDate())) {
        -1L -> getString(R.string.yesterday)
        0L -> getString(R.string.moment_today)
        1L -> getString(R.string.moment_tomorrow)
        else -> getString(R.string.moment_day, (if (then.year == today.year) thisYear else anotherYear).format(then))
    }
    // L'heure ne va jamais seule à la ligne.
    return getString(R.string.moment, day, "${then.hour}:${then.minute.toString().padStart(2, '0')}")
}

/** En heures. Avant, la nuit d'hier n'est pas finie. */
private const val DAWN = 5

/** Après, « ce soir » serait trop proche. */
private val LATEST_FOR_TONIGHT = LocalTime.of(19, 30)

/** Les heures à proposer pour un message programmé, de la plus proche à la plus lointaine. */
fun suggestions(now: ZonedDateTime): List<Pair<Int, ZonedDateTime>> {
    val on = { days: Long, hour: Int -> now.toLocalDate().plusDays(days).atTime(hour, 0).atZone(now.zone) }
    // De 1 à 7 jours. Le dimanche, lundi est déjà « demain ».
    val toMonday = 8L - now.dayOfWeek.value
    val night = now.hour < DAWN
    return listOfNotNull(
        (R.string.this_morning to on(0, 8)).takeIf { night },
        (R.string.tonight to on(0, 20)).takeIf { now.toLocalTime().truncatedTo(ChronoUnit.MINUTES) <= LATEST_FOR_TONIGHT },
        (R.string.tomorrow to on(1, 8)).takeIf { !night },
        when (now.dayOfWeek) {
            DayOfWeek.SUNDAY -> null
            DayOfWeek.MONDAY -> R.string.next_monday to on(toMonday, 8)
            else -> R.string.monday to on(toMonday, 8)
        },
    )
}

fun String.capitalized() = replaceFirstChar { it.uppercase(Locale.FRENCH) }
