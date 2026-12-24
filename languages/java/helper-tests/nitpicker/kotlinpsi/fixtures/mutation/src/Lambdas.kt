package sample.lambdas

class Builder {
    fun with(block: () -> Any?): Builder = this

    fun done(block: () -> Any?) = 1
}

fun runs(first: () -> Unit, second: (Int) -> Unit) = first()

fun values(builder: Builder, names: List<String>) {
    val held = { 1 }
    val empty = {}
    builder.with { val local = 1 }
    builder.with { for (name in names) println(name) }
    var count = 0
    builder.with { count = 2 }
    builder.with { count += 2 }
    builder.with {
        names
            .size
    }
    builder.with(
        {
            if (count > 1) return@with 1
            names.forEach { if (it == "") return@forEach }
            2
        },
    )
    runs({ }, { })
    names.run { builder.with { 1 }.with { 2 }.done { 3 } }
    names[{ 1 }()]
    (fun() { return })()
    (builder.with { 1 })
    println("last")
}

fun discarded(builder: Builder, limit: Int): Any? {
    builder.with { 1 }
    if (limit > 1) builder.with { 2 }
    if (limit > 2) {
        builder.with { 3 }
        builder.with { 4 }
    }
    for (index in 1..limit) builder.with { 5 }
    while (limit > 3) {
        builder.with { 6 }
    }
    when (limit) {
        1 -> builder.with { 7 }
        2 -> {
            builder.with { 8 }
        }
    }
    try {
        builder.with { 9 }
    } catch (failure: IllegalStateException) {
        builder.with { 10 }
    } finally {
        builder.with { 11 }
    }
    val chosen = if (limit > 4) builder.with { 12 } else {
        builder.with { 13 }
        builder.with { 14 }
    }
    val tried = try {
        when (limit) {
            1 -> builder.with { 15 }
            else -> {
                builder.with { 16 }
            }
        }
    } catch (failure: IllegalStateException) {
        builder.with { 17 }
    }
    val nested = {
        builder.with { 18 }
        builder.with { 19 }
    }
    return builder.with { 20 }
}
