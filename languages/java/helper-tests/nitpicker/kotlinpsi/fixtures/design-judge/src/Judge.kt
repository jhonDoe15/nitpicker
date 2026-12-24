package judge

enum class Mode { ON, OFF }

enum class Other { ON }

sealed class Step {
  object Start : Step()
  object Stop : Step()
}

class Reader(val mode: Mode, val step: Step, val name: String, val level: Int) {
  private var items = mutableListOf<Int>()
  private var parts = mutableListOf<Int>()
  private var totals = mutableListOf<Int>()
  private val lookup = mutableListOf<Int>()

  fun compare(other: Reader, given: String, outside: Unknown) {
    if (name == "a") println() else if (level == 1) println()
    if (name == "a" || level == 1) println() else println()
    if (name == "a" || given.isEmpty()) println() else println()
    if (name in setOf("a", "b")) println()
    if (name in other.names()) println()
    if (level < 1) println() else if (level > 2) println()
    if (name.equals("a")) println() else if ("b".equals(name)) println()
    if (name.equals("a", true)) println() else println()
    if (name.startsWith("a")) println() else println()
    if (other.names().first() == "a") println() else println()
    if (outside.name == "a") println() else println()
    if ("a" == "b") println() else println()
    if (name === "a") println() else println()
    if (name == "$given") println() else println()
    if (name == "a\n") println() else println()
    if (level == -1) println() else if (level == +1) println()
    if (level == -level) println() else println()
    if (step == null) println() else println()
    if (name == 'c') println() else if (level == 1_000) println()
    if (name in setOf(given)) println() else println()
    if (name in setOf<String>()) println() else println()
    if (level == -null) println() else println()
    if ((name == "a" || name == "b") || (name == "c" || name == "d")) println()
    if (name == "a") println() else if (name == "b") println() else if (given == "c") println()
    if (name == "a") println()
    if (given == "a") println() else if (given == "b") println()
  }

  fun choose(other: Reader) {
    when {
      name == "a" -> println()
      name == "b" || name == "c" -> println()
    }
    when {
      name == "a" -> println()
      level == 1 -> println()
    }
    when {
      name.isEmpty() -> println()
      else -> println()
    }
    when {
      names() == "a" -> println()
      else -> println()
    }
    when {
      is String -> println()
      else -> println()
    }
    when {
      in setOf("a") -> println()
      else -> println()
    }
    when {
      else -> println()
    }
    when (mode) {
      !in setOf(Mode.ON) -> println()
      else -> println()
    }
    when (mode) {
      in setOf(Mode.ON, Mode.OFF) -> println()
      else -> println()
    }
    when (step) {
      !is Step.Start -> println()
      else -> println()
    }
    when (step) {
      is Step.Start, is Step.Stop -> println()
    }
    when (step) {
      is Reader -> println()
      else -> println()
    }
    when (mode) {
      Mode.valueOf("ON") -> println()
      else -> println()
    }
    when (mode) {
      other.mode -> println()
      else -> println()
    }
    when (mode) {
      Other.ON -> println()
      else -> println()
    }
    when (mode) {
      Mode.LATER -> println()
      else -> println()
    }
    when (val chosen = other.mode) {
      Mode.ON -> println(chosen)
      Mode.OFF -> println()
    }
  }

  fun names() = listOf(name)

  fun assign(other: Reader) {
    this.items = mutableListOf()
    items[0] = 1
    totals += mutableListOf(1)
    other.names().first().length = 1
    this.names().size = 2
    this.names() = 2
    this.parts = listOf(1).toMutableList()
  }

  fun nested(): Int {
    listOf(1).forEach { if (it > 1) return@forEach }
    listOf(1).map { return level }
    fun inner(): Int {
      return 2
    }
    return this.level
  }

  fun escaping(): Any {
    listOf(1).map { return name }
    return this.level
  }

  fun looked(): List<Int> {
    val made = listOf(1).map(fun(x: Int): Int { return x })
    return this.lookup
  }

  fun called() = this.names()
  fun empty() {
    return
  }
  fun either(flag: Boolean) = if (flag) lookup else null
  fun chained(other: Reader) = other.step.names(other)
  fun callChained(other: Reader) = other.names().names(other)
  fun safely(other: Reader?) = other?.names()
  fun ownStep(other: Reader) = this.compare(other, "a", Unknown())
}

fun Reader.names(other: Reader) = other
fun Any.names(other: Reader) = names(other)

fun Reader.level() = this.level
