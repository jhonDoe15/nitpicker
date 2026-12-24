package shop

import kotlin.system.exitProcess as leave
import org.assertj.core.api.Assertions.*
import org.junit.jupiter.api.fail
import shop.support.abortOrder
import tools.*
import tools.error
import tools.fail as localError
import single

class Order(val id: Int, val tags: MutableList<String>) {
  override fun hashCode(): Int = id * tags.size

  fun hashCode(seed: Int): Int = seed

  override fun equals(other: Any?): Boolean = other != null && other === this
}

fun nothingElse(): Nothing = TODO()

fun abortOrder(): Nothing = throw IllegalStateException("order")

fun nothingHere() = null

fun block(): String? {
  return null
}

fun returned(orders: List<Order>): Int {
  return orders.size
}

abstract class Shape {
  abstract fun area(): Double

  val none get() = null

  val sides: Int
    get() = tagsOf(this).size

  var name: String
    get() {
      return label
    }
    set(value) {
      label = value
    }
}

fun chains(orders: List<Order>, client: Client?, box: Box) {
  orders.filter { it.id > 0 }.map { it.tags }.flatten().size.toString()
  client?.send(orders.first(), retry = true) { throw IllegalStateException() }?.close() ?: return
  val total = orders.sumOf { it.id }
  box.total = orders.count()
  (orders).forEach(::println)
  a().b().c().d().e().f().g().h().i().j().k().l().m().n()
  a().orElse { error("none") }.get()
  factory()()
  factory()().start()
  a().b()().c()
  a().(b).c()
  start().also { factory()() }.also { fail("x") }.also { leave(1) }.also { single() }
  start().also { Assertions.fail("a") }.also { org.junit.Assert.fail("a") }
  start().also { other.fail("a") }.also { Assertions.pass("a") }.also { abortOrder() }
  start().also { failBecauseExceptionWasNotThrown(Order::class.java) }.also { failure() }
  start().also { error() }.also { TODO() }.also { nothingElse() }.also { localError() }.also {}
  if (total > 1) close() else open()
  while (total > 1) poll()
  load() ?: throw IllegalStateException()
  load() ?: return
  load() ?: 1
  1.plus(load() ?: 2)
}

fun branches(kind: Int, box: Box): Int {
  if (kind == 1) {
    first()
    return 1
  } else {
    second()
  }
  if (kind == 2) return one() else throw two()
  if (kind == 3) { three() } else {}
  if (four()) {}
  when (kind) {
    one() -> two()
    3 -> { three() }
    else -> null
  }
  try {
    attempt()
  } catch (failure: IllegalStateException) {
    handled()
  } catch (failure: Exception) {
    throw failure
  } finally {
    last()
  }
  return kind.let { wrap(it) }
}

fun results(orders: List<Order>) {
  orders.map { if (it.id > 1) big(it) else small(it) }
  orders.map { order -> when (order.id) { 1 -> one(); else -> many() } }
  orders.map { return@map big(it) }
  orders.map { small(it); big(it) }
  orders.map { load(it) ?: return@map 1 }
  orders.map { load(it) ?: 2 }
  orders.forEach { val held = big(it) }
  orders.forEach { }
  if (orders.isEmpty()) small(orders)
}

fun written(box: Box, counts: IntArray) {
  var name = "a"
  name = "b"
  name += "c"
  name -= "c"
  box.name = name
  box.inner?.name = name
  box.counts[1] = 2
  box.open() = 2
  open() = 2
  box.counts[1] += 2
  counts[0]
  counts[counts[1]] + counts[2]
  this.name = name
  (name) = "d"
  box.name()
}

fun protected(pool: Pool) {
  try {
    pool.start()
  } catch (failure: Exception) {
    throw failure
  }
  try {
    pool.start()
  } catch (failure: Exception) {
    pool.shutdownNow()
    throw failure
  }
  try {
    pool.start()
  } catch (failure: Exception) {
    log(failure)
  }
  try {
    pool.start()
  } finally {
    pool.stop()
  }
  try {
    pool.start()
  } finally {
    factory()()
    log("done")
  }
  try {
    pool.start()
  } finally {
    val done = 1
  }
}

fun thrown(cause: Exception, make: () -> Exception) {
  try {
    throw IllegalStateException("a")
  } catch (failure: Exception) {
    throw java.io.IOException("b")
  }
  try {
    throw IllegalStateException("c")
  } finally {
    throw cause
  }
}

val held = start().value
val made by lazy { start() }
