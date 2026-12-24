package shapes

annotation class Marker(val note: String)

interface Shape {
  val area: Double
  fun draw()
}

data class Point(val x: Int, val y: Int, private var hidden: Int)

class Plain(val x: Int) {
  override fun toString() = "plain"
}

class Worker {
  fun work() {}
}

enum class Color {
  RED,
  GREEN {
    override fun paint() {}
  };

  open fun paint() {}
}

sealed class Signal {
  object Go : Signal()
  object Stop : Signal()
}

sealed interface Mixed {
  object One : Mixed
  class Two : Mixed
}

sealed interface Busy {
  object Bee : Busy {
    fun buzz() {}
  }
}

sealed class Owned {
  companion object : Owned()
}

enum class Empty

class Odd : Single()

class Twice : Shape, Shape

class Extended : Signal.Go()

fun signal(go: Signal.Go, any: Signal) {}

sealed class Lonely

open class Base {
  object Child : Base()
}

private class Secret {
  class Inside
}

internal class Visible {
  protected class Guarded
  private companion object Tools {
    fun help() {}
  }
}

class Host {
  companion object {
    val shared = 1
  }

  inner class Inner
  annotation class Nested
  typealias Alias = Int
}
