package sample.members

typealias Text = String

annotation class Tagged(val name: String = "")

val plain = 1

var isOpen: Boolean
    inline get() = true
    inline set(value) {
        println(value)
    }

inline var size: Int
    get() = 1
    set(value) = println(value)

inline val issue: Int get() = 2

inline val is_low: Int get() = 2

var limited = 1
    private set

var stored = 1
    get() = field + 1
    set(value) {
        field = value
    }

val later by lazy { 1 }

@Tagged("tag")
@JvmName("renamed")
fun original() {}

@Tagged
fun tagged(): Unit = println("tagged")

suspend fun waits(): Int {
    return 1
}

inline fun repeated(times: Int, block: () -> Unit) = block()

fun calls() {
    repeated(1) { println("one") }
    repeated(2) { println("two") }
    both({ 1 }, { })
    ends { println("three") }
}

fun both(first: () -> Int, second: () -> Unit) = second()

fun ends(block: () -> Unit) = block()

fun ends(limit: Int, block: () -> Int) = block()

fun runs(name: String, first: () -> Unit, second: (Int) -> Unit) = first()

class Accessors {
    inline val shown: Int get() = 1

    val delegated by lazy { 2 }
}
