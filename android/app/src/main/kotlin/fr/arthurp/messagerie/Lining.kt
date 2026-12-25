package fr.arthurp.messagerie

/**
 * La doublure de l'enveloppe, comme celles qui cachent le contenu d'une lettre.
 *
 * Elle est dessinée à partir de l'ID : chaque caractère donne une colonne de cinq carreaux,
 * un par bit. Deux personnes du même nom n'ont pas la même. Le même dessin que sur le site,
 * dans web/src/lib/lining.ts.
 */
object Lining {
    /** Le même que dans crates/proto/src/code.rs. */
    private const val ALPHABET = "23456789ABCDEFGHJKMNPQRSTVWXYZ"
    const val ROWS = 5
    const val COLUMNS = 8

    /** Le côté d'un carreau. */
    const val SIZE = 24f
    const val EXAMPLE_ID = "K7Q4-9MTX"

    /** L'orientation de chaque carreau, colonne par colonne. */
    fun tiles(id: String): List<Boolean> = id.replace("-", "").flatMap { character ->
        val value = ALPHABET.indexOf(character)
        List(ROWS) { bit -> (value shr bit) and 1 == 1 }
    }
}
