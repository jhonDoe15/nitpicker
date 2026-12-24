package entries

annotation class Tool

@Tool
class Made(val size: Int) {
  constructor() : this(1)
}

class Plain(val size: Int, private val gate: Gate) {
  @Tool
  val shown get() = size

  @get:Tool
  val other get() = size

  val program = Program

  val tagged
    @Tool get() = size

  val bare get() = size

  @Tool
  fun tool() = size

  fun main() = size

  override fun toString() = "plain"

  override fun ready() = true

  fun ask(given: Plain) {
    if (given.gate.ready()) println()
    if (given.program.main()) println()
    if (given.gate++.ready()) println()
    if (println(given.gate).ready()) println()
    if (listOf(1).add(given.gate)) println()
    if (other(given).gate) println()
  }
}

inline class Gate(val open: Boolean) {
  fun ready() = open
}

object Program {
  fun main() = println()
}

interface Base {
  fun main()
}

fun main() = println()

fun Plain.main() = println()

val computed get() = 1

@Tool
val marked get() = 1
