package fr.arthurp.messagerie

/** Ni espace, ni chevron, ni caractère qui retourne le sens de l'écriture. */
private val CANDIDATE = Regex(
    "(?<![\\p{L}\\p{N}])https?://[^\\s<>\"«»\u202A-\u202E\u2066-\u2069]+",
    RegexOption.IGNORE_CASE,
)
private const val PUNCTUATION = ".,;:!?…'’*_"
private val BRACKETS = mapOf(')' to '(', ']' to '[', '}' to '{')

/** Où sont les liens dans un message. */
fun links(text: String): List<IntRange> = CANDIDATE.findAll(text).mapNotNull { found ->
    val link = withoutEnd(found.value)
    // Il faut une adresse après « https:// ».
    val host = link.substringAfter("://", "")
    if (host.firstOrNull()?.isLetterOrDigit() != true && !host.startsWith("[")) return@mapNotNull null
    found.range.first..<found.range.first + link.length
}.toList()

/** La ponctuation de la phrase, ou la parenthèse qui entoure le lien, n'en est pas. */
private fun withoutEnd(link: String): String {
    var kept = link
    while (kept.isNotEmpty()) {
        val last = kept.last()
        val opening = BRACKETS[last]
        val ends = if (opening == null) last in PUNCTUATION
        else kept.count { it == last } > kept.count { it == opening }
        if (!ends) break
        kept = kept.dropLast(1)
    }
    return kept
}

/** Le secret d'un lien d'ami, s'il en est un. */
fun invitationSecret(link: String?): String? =
    link?.substringAfter("#ami/", "")?.takeIf(String::isNotEmpty)
