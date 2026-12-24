package shapes

fun twice(value: Int) = value

fun twice(value: String) = value

fun twice(value: List<Int>) = value

fun twice(value: List<String>) = value

fun String.twice() = this

fun Int.twice() = this

fun untyped(value) = value

fun untyped(value, other: Int) = value

private fun local() {}

class Built(val name: String, size: Int) {
  protected constructor(size: Int) : this("", size)

  constructor() : this(1) {
    println()
  }
}

class Blocks : Base() {
  val count = 1
  val made = make()
  val Int.doubled get() = this * 2

  init {
    println()
  }
}

class Idle : Shape {
  val count = 1
  override val area = 1.0
  override fun draw() = Unit
}

class Lazy : Shape by helper {
  val late by lazy { 1 }
  lateinit var later: String
}

open class Hidden private constructor(size: Int)

open class Half protected constructor(size: Int)

object Single {
  init {
    println()
  }
}
