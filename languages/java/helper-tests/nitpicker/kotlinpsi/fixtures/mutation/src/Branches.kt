package sample.branches

import java.util.concurrent.TimeUnit

enum class Level { LOW, MIDDLE, HIGH }

inline fun <T> measured(block: () -> T): T = block()

fun decide(level: Level, limit: Int, names: List<String>, other: String?): Int {
    if (
        limit > 3
    ) return 1
    for (
        (index, name) in names
            .withIndex()
    ) println(index)
    for (name in names) {
        println(name)
    }
    while (limit < 0) break
    do {
        println(limit)
    } while (
        limit == 9
    )
    val sum = limit +
        1
    val open = !names.isEmpty()
    val negative = -limit
    val forced = other!!
    var counted = limit
    counted++
    val size = other
        ?.length
    val fallback = other
        ?: "none"
    val within = limit in 1..3
    val typed = other is String
    val cast = other as
        String
    val safe = other as? String
    val found = names
        .firstOrNull()
    measured { println(found) }
    println(names.size)
    (names::size)()
    return sum
}

fun whenShapes(level: Level, limit: Int, other: Any?): Int {
    when (level) {
        Level.LOW -> println("low")
        Level.MIDDLE, Level.HIGH -> println("more")
    }
    when {
        limit > 1 -> println("one")
        else -> println("other")
    }
    when (limit) {}
    val chosen = when (level) {
        Level.LOW -> 1
        Level.MIDDLE,
        Level.HIGH,
        -> 2
    }
    println(when (level) { Level.LOW -> 1; else -> 2 })
    println(
        when (level) {
            Level.LOW, Level.MIDDLE -> 1
            Level.HIGH -> 2
        },
    )
    val single = when (level) { Level.LOW -> 1; Level.MIDDLE -> 2; Level.HIGH -> 3 }
    val guarded = when (val held = other) {
        is String if held.length > 2 -> 1
        else -> 2
    }
    return when (level) {
        Level.LOW -> chosen
        Level.MIDDLE -> single
        Level
            .HIGH -> guarded
    }
}

fun body(level: Level) = when (level) {
    Level.LOW -> 1
    Level.MIDDLE -> 2
    Level.HIGH -> 3
}

fun subjectless(limit: Int) = when {
    limit > 1 -> 1
    else -> 2
}

fun guardedElse(open: Boolean, limit: Int): Int {
    when (limit) {
        1 -> println("one")
        else if open -> println("open")
        else -> println("other")
    }
    return when (open) {
        true -> 1
        false -> 2
        else if limit > 1 -> 3
    }
}
