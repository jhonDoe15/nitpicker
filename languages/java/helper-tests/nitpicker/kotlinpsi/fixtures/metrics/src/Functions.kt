package shop

import java.util.*
import java.io.File as Source

/** Reads one value. */
fun read(size: Int, other: Int = if (size > 1) 2 else 3, block: () -> Unit = { println() }) {
  if (size > 1) return
  if (size > 2) {
    println()
  } else if (size > 3) {
    println()
  } else println()
  while (size > 1) println()
  do {
    println()
  } while (size > 1 && size < 2 || size == 3)
  for (index in 0..size) {
    if (index > 1) for (inner in 0..index) println(inner) else println()
  }
  when (size) {
    1 -> println()
    2 -> if (size > 1) println() else println()
    3 -> {
      println()
    }
    else -> println()
  }
  val chosen = if (size > 1) 1 else 2
  val picked = when (size) {
    1 -> 1
    else -> 2
  } ?: size + 1
  if (size > 1) else println()
  if (size > 1);
  while (size > 2);
  while (size > 3) if (size > 4) println()
  if (size > 3) if (size > 4) println()
  try {
    println()
  } catch (failure: Exception) {
    println()
  }
  object : Runnable {
    override fun run() {
      if (size > 1) println()
    }
  }
  // the last comment
}

inline fun inlined(block: () -> Unit) = run { block() }

private inline fun nestedInline() {
  listOf(1).forEach { println(it) }
  val local = { println() }
  fun inner() = println()
}

fun String.Companion.named() = 1

fun List<Int>.shaped(vararg values: Int) = fun(value: Int): Int = value

abstract fun missing()

fun held() {
  val lambda = { value: Int -> println(value) }
  val function = fun(value: Int) = println(value)
  val named = fun inner() = 1
  val wrapped = ({ println() })
  val built = listOf(1).map { it + 1 }
  val both = pick({ 1 }, { 2 })
  val none = pick(1)
  val branched = if (none) { 1 } else { 2 }
  val chosen = none ?: { 1 }
  val plain = 1
  val later by lazy { println() }
  val delegated by plain
  val empty = {}
  val (first, second) = pair
  fun abstractInner()
  class Local {
    fun run() = 1
  }
}

val top = { println() }
val bodiless = fun(value: Int)
val otherwise = when { else -> 1 }
val initialized = if (top) 1 else 2
val nested = when (top) {
  1 -> { println() }
  else -> listOf(1).forEach { println() }
}
val blocks = run { 1 }.also { println() }
val lazily by lazy { if (top) 1 else 2 }
val catching = try { 1 } finally { 2 }
var accessed: Int = 1
  get() = field
  set(value) {
    if (value > 1) field = value
  }
var restricted: Int = 1
  private set
inline val inlinedProperty: Int
  get() = 1
val inlinedAccessor: Int
  inline get() = listOf(1).map { it }.size
