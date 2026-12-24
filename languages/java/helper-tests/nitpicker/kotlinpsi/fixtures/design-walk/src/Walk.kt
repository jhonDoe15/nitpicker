package walk

class Gate(val open: Boolean, val size: Int) {
  val state get() = open
  private val _list = mutableListOf<Int>()
  val list: List<Int> = _list

  fun ready() = open
  fun close() {}
  fun close(force: Boolean) {}
}

@JvmInline
value class Code(val text: String) {
  fun ready() = true
}

class Text {
  fun ready() = true
  override fun equals(other: Any?) = true
}

class Mild {
  fun ready() = true
  fun equals(a: Int, b: Int) = true
}

data class Box(val open: Boolean) {
  fun ready() = true
}

class Panel {
  private val gate = Gate(true, 1)
  private var moving = Gate(true, 1)
  private val late by lazy { Gate(true, 1) }
  private val asked get() = gate
  private val code = Code("a")
  private val text = Text()
  private val mild = Mild()
  private val box = Box(true)
  private val count = 1
  private val mystery = locate()
  private val items = mutableListOf<Int>()
  private var kept = mutableListOf<Int>()
  private var lost = mutableListOf<Int>()

  fun choose(other: Panel, given: Gate, vararg many: Gate) {
    if (gate.ready()) println()
    if (moving.ready()) println()
    if (late.ready()) println()
    if (asked.ready()) println()
    if (code.ready()) println()
    if (text.ready()) println()
    if (mild.ready()) println()
    if (box.ready()) println()
    if (count.ready()) println()
    if (mystery.ready()) println()
    if (gate.open) println()
    if (gate == other.gate) println()
    if (gate.equals(given)) println()
    if ((gate)!!.ready()) println()
    if (count > 1 && gate.open || moving.open) println()
    if (println(gate.open)) println(gate.open)
    if (other.gate.open) println(other.gate.open)
    if (given.open) given.size
    while (given.open) given.close()
    do given.close() while (gate.open)
    when (gate.open) {
      true -> gate.close()
      other.gate.open -> gate.close(true)
      else -> println(gate.size)
    }
    when {
      gate.open -> gate.close()
      else -> given.open
    }
    val lone = other.gate.open
    count + gate.size
    run { gate.open }
    given.state
    given.list
    gate.state.not()
    given.list.size
    gate.use { it.ready() }
    Panel.shared.state
    Panel.shared
    Panel.table
    Panel.view
    Panel::choose
    ::outside
    this::choose
    kept = mutableListOf()
    lost = loadAll()
    (kept) = mutableListOf()
    this.kept = mutableListOf()
    this.lost = other.lost
    other.kept = other.lost
    count = 2
    count += 1
    println(many)
    choose(other, given, *many)
  }

  fun ask(other: Panel) {
    if (other.gate.ready()) println()
    if ((other.gate)!!.ready()) println()
    if (other.moving.ready()) println()
    if (other.late.ready()) println()
    if (other.asked.ready()) println()
    if (other.code.ready()) println()
    if (other.text.ready()) println()
    if (other.mild.ready()) println()
    if (other.box.ready()) println()
    if (other.count.ready()) println()
    if (other.mystery.ready()) println()
    if (other.gate.equals(gate)) println()
    if (other.gate.size > 1) println()
    given.state()
    other.gate.state()
  }

  fun aliases(given: Gate) {
    val gateAlias = gate
    val moved = moving
    var changing = given
    var steady = given
    changing = gate
    gateAlias.close()
    moved.close()
    changing.close()
    steady.close()
    given.let { it.close() }
    given.let { inner -> inner.close() }
    listOf(given).forEach { it.close() }
    with(given) { close() }
    given.apply { close() }
    given.run { close(true) }
    given.run { missing() }
    Unknown().apply { close() }
    gate.apply { shut() }
    top.close()
    this.gate.close()
    shared.close()
    items.add(1)
    given.list.add(1)
    val list = given.list
    list.add(1)
    run {
      val list = 1
      list
    }
    val state = given.state
    state.add(1)
    list
  }

  companion object {
    val shared = Gate(true, 1)
    val table = listOf(::outside)
    val view get() = shared

    fun look() = Panel.view
  }

  inner class Lamp {
    fun reach() {
      gate.close()
      shared.close()
      this@Panel.gate.close()
    }
  }
}

val top = Gate(true, 1)

fun outside() = ::outside

fun Panel.beyond(given: Panel) {
  top.close()
  given.beyond(this)
  gate.close()
  if (gate.ready()) println()
  other()
}

fun Gate.measure(): Boolean {
  if (open) return size > 1
  close()
  state
  return top.open
}

fun String.hosts() {
  fun Gate.inside() = open
}

fun plain(step: Step.Start, named: Named) {
  fun Gate.inside() = open
  step.weight
  named.title
}

interface Named {
  val title: String
}

fun last(count: Int, value: Gate) = second(value)

fun first(value: Gate) = second(value)

fun second(value: Gate): Unit = third(1, value)

fun third(count: Int, value: Gate) {
  value.close()
}

fun fourth(value: Gate) {
  return value.close()
}

fun fifth(value: Gate): Int {
  third(1, top)
}

fun sixth(value: Gate) {
  third(count = 1, value = value)
}

fun seventh() = outside()
fun eighth(value: Gate) = value.let { outside() }
