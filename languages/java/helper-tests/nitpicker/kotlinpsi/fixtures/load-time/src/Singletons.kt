package shop

import java.io.File

val config = read(File("a"))
val delegated by lazy { read(File("b")) }
val sized: Int
  get() = read(File("c"))
val bare: Int
val counted = lines("a")
val handler = object : Handler {
  val inner = read(File("d"))
  init {
    read(File("e"))
  }
}

@Marked(name = file("f"))
val marked = files.first

fun read(file: File): String = file.readText()

fun read(name: String): String = File(name).readText()

fun File.lines(name: String) = size

fun unused() = File("g").readText()

object Settings {
  private val root = this.load().parent
  private val again = load("a", 1)
  private val total: Int = files.size
  init {
    val local = File("h").readText()
    val typed: Int
    val _ = local
    var number = 1
    helper()
    other.helper()
  }

  private fun load() = File("i").readText()

  private fun load(name: String, vararg rest: Int) = File(name).readText()

  private fun helper() {
    val inHelper = File("j").readText()
    this@Settings.root.path
    super.toString().path
    (1 + 2).coerceAtLeast(3).path
    items[0].path
  }

  val listed: List<Int>
    field = mutableListOf(1)

  fun later() {
    val local = File("k").readText()
  }

  class Nested {
    val field = File("l").readText()
  }
}

class Plain {
  val field = File("m").readText()
}

interface Port {
  val field: Int
    get() = File("n").readText()
}
