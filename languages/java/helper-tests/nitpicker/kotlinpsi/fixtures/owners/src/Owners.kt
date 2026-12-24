package shop

import com.google.inject.Injector
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout

val topLevel: Injector = locate()
val waited = CompletableFuture.supplyAsync { 1 }.get(1, TimeUnit.SECONDS)
val late = CompletableFuture.supplyAsync { 1 }.orTimeout(1, TimeUnit.SECONDS)
val open = state == 1 || state == 2

fun loose(input: java.io.InputStream, state: Int) {
  input.use { it.read() }
  runBlocking { withTimeout(5) { load() } }
  val known = state == 1 || state == 2
}

private class Hidden(val injector: Injector) {
  internal val state = 1
  val stopped = state == 1 || state == 2
  val read = open().use { it.read() }
  val answer = task.get(1, TimeUnit.SECONDS)

  fun inHidden() {}

  class Nested {
    fun inNested() = 1
  }
}

internal open class Counter(start: Int) {
  constructor() : this(0)
  constructor(text: String) : this(text.toInt())

  private fun hidden() = Unit

  fun stop(task: CompletableFuture<Int>, state: Int): Boolean {
    task.get(1, TimeUnit.SECONDS)
    task.orTimeout(1, TimeUnit.SECONDS)
    use { it.read() }
    (open())()
    open().use { it.read() }
    return state == 1 || state == 2
  }
}

class Tall : Counter {
  constructor(size: Int) : super(size)
  constructor(size: Int, vararg rest: Int) : super()

  companion object {
    fun of() = Tall(1)
  }
}

class Alone {
  constructor(size: Int) : super()
  constructor()
}

val anonymous = object : Runnable {
  val injector: Injector = locate()

  constructor()

  override fun run() {
    val callback = fun(value: Int) = value
    fun local() = 1
  }
}

fun helper(name: String) = lazy { name.trim() }

val prepared by lazy { helper("a") }
val direct = helper("b")
