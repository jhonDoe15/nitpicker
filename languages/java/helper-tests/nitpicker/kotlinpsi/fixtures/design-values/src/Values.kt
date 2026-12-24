package values

import java.util.Collections
import java.util.Collections.sort
import java.util.Collections.shuffle as mix
import other.rotate

class Store {
  private val rows = mutableListOf<Int>()
  val open get() = rows
  val shown: List<Int> get() = rows

  fun load() = rows
  fun row(index: Int) = this
  fun add(row: Store) = this
  fun close() {}
  fun check(row: Store?): Boolean = true

  fun touch(other: Store) {
    other.load().add(1)
    other.load().size
    other.load()!!.add(1)
    other.load()++
    (other.load()).clear()
    (other.load() as MutableList<Int>).remove(1)
    1 as Int
    println(other.load())
    other.load().also { it.add(1) }
    other.load().also { rows -> rows.add(1) }
    other.load().also { rows -> println(rows) }
    other.load().also { other.add(1) }
    other.load().also { (a, b) -> a.add(1) }
    other.load().apply { add(1) }
    other.load().apply { this.clear() }
    other.load().apply { size }
    other.load().apply { println() }.add(2)
    other.load().let { it.add(1) }
    other.load().let { it.size }.add(1)
    other.load().run { sort() }
    other.load().run { missing()() }
    other.load().let(::println)
    other.load().also(::println).add(1)
    other.load().map { it }
    other.load().also { it.add(1) }.also { println() }
    rotate(other.load(), 1)
    unknown().apply { close() }
    other.row(1).also { close() }
    missing().run { close() }
    other.load().missing()
    other.load().size.inc()
    with(other.load()) { add(1) }
    with(other.load()) { size }
    with(1, other.load()) { add(1) }
    without(other.load()) { add(1) }
    listOf(1).with(other.load()) { add(1) }
    missing()(other.load())
    other.load()[0] = 1
    other.load()[0] += 1
    other.spare = other.load()[0]
    other.load()[0]
    println(other.load()[0] == 1)
    other.rows[other.load()] = 1
    1 == other.load()[0]
    other.load() += 1
    other.load() -= 1
    other.load() == rows
    rows == other.load()
    Collections.sort(other.load())
    java.util.Collections.swap(other.load(), 0, 1)
    Collections.max(other.load())
    Other.sort(other.load())
    sort(other.load())
    fill(other.load(), 1)
    mix(other.load())
    copy(1, other.load())
    println(1, other.load())
    println(list = other.load())
    println({ other.load() })
    println { other.load() }
    other.row(1).add(other)
    other.row(1).also { it.add(other) }
    other.load().also { }.also { }.also { }.also { }.also { }.also { }.also { }.also { }.also { it.add(1) }
    if (other.load() != null) other.close()
    return other.load()
  }

  fun locals(other: Store) {
    val first = other.load()
    first.add(1)
    val second = other.load().also { println() }
    println(second)
    second.clear()
    val third = other.load()
    println(third)
    var fourth = other.load()
    fourth = rows
    fourth.add(1)
    var fifth = other.load()
    fifth.add(1)
    var sixth = other.row(1)
    (sixth)++
    sixth.close()
    var seventh = other.row(1)
    --seventh
    !seventh
    seventh.close()
    var eighth = other.row(1)
    eighth += 1
    var ninth = other.row(1)
    other = ninth
    -ninth
    println(ninth + 1)
    ninth.close()
    var tenth = other
    tenth.close()
    other.first.close()
    first()
    val typed: first = other.row(1)
    val object1 = other.row(1)
    object1.close()
    val (left, right) = other.row(1)
    left.close()
    fun local(): Store {
      val inside = other.load()
      inside.add(1)
      return other
    }
    val lone = other.load()
    other.lone.clear()
    other.rows += other.load()
    val loop = other.load()
    for (item in loop) item.close()
    try {
      other.close()
    } catch (problem: Exception) {
      problem.close()
    }
  }

  fun aliases(given: Store) {
    val a = given
    val b = a
    val c = b
    val d = c
    val e = d
    val f = e
    a.close()
    b.close()
    c.close()
    d.close()
    e.close()
    f.close()
    var g = a
    g = b
    val h = g
    h.close()
    val i = h
    i.close()
    given.let { x -> val y = x; y.close(); y.let { it.close() } }
    val j = this
    j.close()
    val k = this.rowsOwner
    k.close()
    val l = given.rowsOwner
    l.close()
    val m = given.row(1)
    m.close()
    run {
      val m = given.row(2)
      m.close()
    }
    this.rowsOwner.close()
    given.rowsOwner.close()
    this.row(1).close()
    top.close()
    this.missing.close()
    Shared.close()
    Shared.inner.close()
    listOf(given).forEach { it.close() }
    unknown { it.close() }
  }

  val rowsOwner = Store()
  val next: Store = Store()
  val far = Far()
  var spare = 1

  fun follow() {
    println(this.next.next)
    println(this.next.spare)
    println(this.next.open)
    println(this.far.size)
    val made = object : Runnable {
      val kept = rowsOwner.load()
      override fun run() {
        kept.add(1)
      }
    }
  }

  fun statements(other: Store) {
    other.close()
    try {
      other.close()
      other.close()
    } finally {
      other.close()
      println()
      other.close()
    }
    try {
      println()
      try {
        println()
      } catch (problem: Exception) {
        other.close()
      } finally {
        println()
      }
      other.close()
    } catch (problem: Exception) {
      other.close()
    }
    try {
      println()
      try {
        println()
      } catch (problem: Exception) {
        println()
      }
    } finally {
      other.close()
      run { other.close() }
      thread { other.close() }
      object : Runnable {
        override fun run() {
          other.close()
        }
      }
    }
    val made = try { other.close() } finally { other.close() }
    run {
      other.close()
    }
    if (other.check(null)) {
      other.close()
    }
  }

  fun uses(given: Store, other: Store, third: Store, fourth: Store, fifth: Store) {
    if (given == null) println()
    if (null != given) println()
    if ((given) === null) println()
    if (given !== null) println()
    if (given is Store) println()
    if (other == rows) println()
    if (1 == other) println()
    if (third > null) println()
    listOf(1).unseen { println(fourth) }
    check(*fourth)
    val made = object : Runnable {
      override fun run() {
        check(fifth)
      }
    }
    class Local { fun go() = fifth.close() }
    fun nested() = check(fifth)
  }

  fun spread(given: Store, other: Store) = pass(*given, other)

  fun lambda(given: Store) = later { check(given) }

  fun own(given: Store) {
    if (given == null || given is Store) given.check(given)
    println(given.open.size)
  }

  fun pass(vararg given: Store, other: Store) = other.check(other)
}

object Shared {
  val inner = Store()
  fun close() {}
}

val top = Store()

fun Store.extended(other: Store) {
  this.close()
  close()
  rowsOwner.close()
  this.rowsOwner.close()
  other.close()
  apply { close() }
}

fun <T> mystery(block: T.() -> Unit) {}

fun String.described() {
  mystery<Any> { (this as Store).close() }
  unknown { (this@described as Store).close() }
  val made = object : Runnable {
    override fun run() {
      (this as Store).close()
    }
  }
}

fun enclosed(given: Store, other: Store) {
  val made = object : Runnable {
    val kept = given.open
    override fun run() = Unit
  }
  println(other.open)
}

fun Missing.extended(other: Unknown) {
  other.apply { this.close() }
  other.let { this.close() }
  this.close()
  apply { close() }
}

class Far : Outside() {
  val size = 1

  fun near() = 1
}

fun far() = Far()

class Near(val store: Store) {
  private const val LIMIT = 1
  val rows = store.load()
}

fun reaching(given: Far) {
  far().apply { seen() }
  given.apply { seen() }
  given.near()
  far().near()
}

fun topLevel(other: Store) {
  this.close()
  other.close()
}
