package bindings

val top = Thing()
val topAlso = top
private val topHidden = top
val computed: Thing
  get() = field.go()
val String.lengthy: Thing
  get() = field.go()

class Thing(val made: Thing, passed: Thing, val initial: Thing = passed) {
  val first = passed
  val field = Thing()
  var kept: Thing = passed
    get() {
      field.go()
      return field
    }
    set(value) {
      value.go()
      field = value
    }
  val String.extended: Thing
    get() = field
  val blurred: Thing
    get() = unknown { field.go() }

  constructor(second: Thing) : this(second, second) {
    second.go()
    passed.go()
  }

  init {
    passed.go()
    made.go()
  }

  fun go() = this

  fun names(given: Thing, other: Any) {
    given.go()
    made.go()
    passed.go()
    later.go()
    val later = given
    later.go()
    val given = later
    given.go()
    val shadow = shadow.go()
    val (one, two) = given
    one.go()
    three.go()
    println()
    for (each in listOf(given)) {
      each.go()
      given.go()
    }
    for (each in each) println()
    for ((left, right) in given) {
      left.go()
      right.go()
      neither.go()
    }
    for (item in listOf(1)) item.go()
    try {
      failed.go()
    } catch (failed: Thing) {
      failed.go()
      other.go()
    }
    when (val subject = given) {
      is Thing -> subject.go()
      else -> given.go()
    }
    when (val subject = subject.go()) {
      else -> Unit
    }
    when (given) {
      made -> given.go()
    }
    when {
      made == given -> given.go()
    }
    listOf(given).forEach { it.go() }
    listOf(given).forEach { each -> each.go() }
    listOf(given).forEach { (a, b) -> b.go() }
    listOf(given).forEach { each -> it.go() }
    listOf(given).forEach { println(given) }
    top.go()
    topAlso.go()
    topHidden.go()
    Thing.shared.go()
    shared.go()
    fun local(inner: Thing) {
      inner.go()
      given.go()
    }
  }

  companion object {
    val shared = top
  }

  class Inside {
    fun up() {
      shared.go()
      made.go()
      top.go()
    }
  }
}

enum class Level(val weight: Int) {
  LOW(1);

  fun title() = name + ordinal + weight + other
}

fun Thing.reach() {
  made.go()
  shared.go()
  top.go()
  unknown { made.go() }
  unknown { top.go() }
  unknown { Thing }
}

class Shadowed {
  val top = 1

  fun use() = unknown { top }

  fun nested() = unknown { Thing.shared }

  inner class Both {
    fun use() = top
  }
}

class External : Elsewhere() {
  fun use() = top.go()

  companion object {
    val inside = top
  }
}
