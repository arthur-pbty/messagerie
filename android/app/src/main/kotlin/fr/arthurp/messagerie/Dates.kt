package fr.arthurp.messagerie

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

private fun format(pattern: String) = DateTimeFormatter.ofPattern(pattern, Locale.FRENCH)

private val time = format("HH:mm")
private val weekday = format("EEEE")
private val thisYear = format("EEEE d MMMM")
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

private fun String.capitalized() = replaceFirstChar { it.uppercase(Locale.FRENCH) }
