package shop

import com.google.inject.Injector
import java.time.Clock
import org.springframework.web.bind.annotation.ExceptionHandler as Handles

typealias Handler = Map<String, List<Int>>

object Registry {
  val injector: Injector = locate()
}

data class Point(val x: Int, var y: Int = 0)

enum class Color(val code: Int) {
  RED(1),
  GREEN(2) {
    override fun label() = "g"
  };

  open fun label() = "c"
}

abstract class Shape(protected val name: String) {
  abstract val sides: Int
  abstract fun area(): Double

  val title: String
    get() = name.trim()

  var size = 0
    get() = field + 1
    set(value) {
      field = value
    }

  var hidden: Int
    get() = 1
    set(value) = store(value)

  var stored: Int
    get() = field
    set(value) {
      field = value
    }

  val quiet = 1
    @JvmName("quiet") get

  val both: Int by lazy { 1 }

  init {
    println(name)
  }

  protected fun shown() = name

  private inline fun <reified T> each(crossinline first: () -> T, noinline second: () -> T) {
    first()
  }
}

class Lazy : Base({ 1 }) {
  constructor() : this({ 2 })

  @Handles
  fun handle(error: Exception) = error.message
}

interface Named {
  val label: String
  fun rename(to: String)
}

class Watch {
  val source: Clock = Clock.systemUTC()

  companion object Factory {
    val shared = Watch()
  }

  private companion object {}

  fun forwarded() = helper<String>("a")
  fun wrapped() {
    return (helper("b"))
  }
  fun nameless() = (open())()
  fun outer(): Any {
    class Inside {
      val depth = 1
    }
    val (left, right) = Point(1, 2)
    return Inside()
  }
}
