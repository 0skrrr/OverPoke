package app.overpoke.data

/** Vivillon pattern names, in the order of the core's `vivillon::PATTERNS`. */
object Vivillon {
    val NAMES = listOf(
        "Archipelago", "Continental", "Elegant", "Fancy", "Garden", "High Plains", "Icy Snow", "Jungle", "Marine", "Meadow",
        "Modern", "Monsoon", "Ocean", "Poké Ball", "Polar", "River", "Sandstorm", "Savanna", "Sun", "Tundra",
    )

    /** A stored pattern value (1–20, 21 = not one OverPoke has learned) as text. */
    fun label(value: Int): String = NAMES.getOrNull(value - 1) ?: "(new pattern?)"
}
