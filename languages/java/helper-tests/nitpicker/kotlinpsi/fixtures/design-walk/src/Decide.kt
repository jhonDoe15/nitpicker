package walk

import walk.Other.Only
import walk.Step.Start
import walk.Step.Stop
import walk.Step.Stop as Halt

enum class Mode { ON, OFF, IDLE }

sealed class Step {
  val weight = 1

  object Start : Step()
  object Stop : Step()
}

sealed class Other {
  object Only : Other()
}

class Machine(val mode: Mode, val step: Step, val level: Int, var name: String) {
  private val items = mutableListOf<Int>()
  private val title get() = name
  private val parts = mutableListOf<Int>()

  fun decide(given: Machine, mystery: Any, loose: Mode) {
    when (mode) {
      Mode.ON, Mode.OFF -> println()
      Mode.IDLE -> println()
    }
    when (mode) {
      ON -> println()
      OFF -> println()
      else -> println()
    }
    when (step) {
      Step.Start -> println()
      is Step.Stop -> println()
    }
    when (step) {
      is Other.Only -> println()
      else -> println()
    }
    when (step) {
      is Mode -> println()
      else -> println()
    }
    when (step) {
      is Mystery -> println()
      else -> println()
    }
    when (step) {
      Only -> println()
      else -> println()
    }
    when (step) {
      Halt -> println()
      else -> println()
    }
    if (step == Halt || Halt == Start) println()
    if (step == Only) println()
    when (given.title) {
      "a" -> println()
      else -> println()
    }
    when (step) {
      Other.Only -> println()
      else -> println()
    }
    when (level) {
      1, 2 -> println()
      in listOf(3, 4) -> println()
      else -> println()
    }
    when (given.level) {
      1 -> println()
      2 -> println()
    }
    when (mystery) {
      1 -> println()
      2 -> println()
    }
    when (loose) {
      Mode.ON -> println()
      Mode.OFF -> println()
    }
    when (level) {
      Start -> println()
      Only -> println()
      else -> println()
    }
    if (mode == Mode.ON) println() else if (mode == Mode.OFF) println() else println()
    if (level == 1 || level == 2) println()
    if (Start == step) println() else if (step == Start) println()
    if (println() == 1 || println() == 2) println()
    if (given.name == "a") println() else if (given.name == "b") println()
  }

  fun pick(flag: Boolean) = if (flag) items else parts

  fun items(flag: Boolean): List<Int> {
    if (flag) {
      return synchronized(this) { items }
    }
    return items
  }

  fun same(flag: Boolean) = when (flag) {
    true -> { items }
    else -> run { println(); items }
  }

  fun hollow() = run { }
  fun shaped() = this.items
  fun outer(other: Machine) = other.items
  fun local(): List<Int> {
    val items = listOf(1)
    return items
  }
}

fun Machine.stretched() = name

fun Machine.steps() = when (step) {
  Start -> 1
  Stop -> 2
}

fun starts(step: Step) = when (step) {
  Start -> 1
  Stop -> 2
}
