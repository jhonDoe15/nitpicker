@file:Marked

package shop

class Plain(val first: Int, second: Int, var third: Int) : Base < Int > (first), Port by other, Named {
  private val field = { println() }
  val computed: Int
    get() = 1
  val backed: Int = 1
    get() = field
  val declared: Int
  lateinit var late: String
  val delegated by lazy { 1 }

  init {
    println()
  }

  init {}

  constructor() : this(1, 2, 3)

  constructor(first: Int) : this(1, 2, 3) {
    println { first }
  }

  fun one() = 1

  inner class Inner {
    fun two() = object : Runnable {
      override fun run() = 1
    }
  }

  companion object {
    const val CONSTANT = 1
    fun three() = 1
  }
}

abstract class Base<T>(val size: Int = if (size > 1) 1 else 2) : Any() {
  abstract val open: Int
}

interface Port {
  val open: Int
  fun run()
}

enum class Level(val size: Int) : Port {
  LOW(1) {
    override fun run() = 1
  },
  HIGH(2);

  val field = 1
}

data class Pair(val first: Int, val second: Int)

annotation class Marked(val name: String)

object Single : java.lang.
  Object() {
  val field = object : Port {
    class Hidden
  }
}

typealias Name = String
