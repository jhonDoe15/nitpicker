package shop

import java.nio.file.Path
import java.nio.file.Paths

class Files(private val root: File, count: Int) {
  private val typed: java.io.File? = null
  private val made = File("a")
  private val copied = made
  private val lazily by lazy { File("a") }

  fun other() = 1

  suspend fun receivers(lines: List<String>, nested: Array<out List<Int>>, map: Map<String, Int>, untyped: Listing) {
    val early = File("a").parentFile
    root.read()
    count.read()
    typed.read()
    made.read()
    copied.read()
    lazily.read()
    early.read()
    late.read()
    late.absent.read()
    root.(made).read()
    unknown.read()
    this.read()
    "text".read()
    (root).read()
    File("a").read()
    file("a").read()
    root.toPath().read()
    root.toPath()?.read()
    root.absolute().read()
    Paths.get("a").read()
    Path.of("a").read()
    Path.from("a").read()
    paths.of("a").read()
    connection.connection.read()
    a.b.connection.read()
    a.connection.connection.read()
    a.b.C.read()
    a.b().C.read()
    load().b.C.read()
    a.b.C::read.invoke()
    val late = 1
    val one = made
    val two = one
    val three = two
    val four = three
    val five = four
    five.read()
    four.read()
    val before: File = made
    before.read()
    lines.forEach { it.read() }
    lines.forEach { line -> line.read() }
    lines.forEach { line: File -> line.read() }
    lines.forEach { (first, second) -> first.read() }
    lines.mapIndexed { index, line -> line.read() }
    lines.filterIndexed { it.read() }
    lines.let { it.read() }
    (nested).map { it.read() }
    map.map { it.read() }
    untyped.forEach { it.read() }
    made.forEach { it.read() }
    unknown.forEach { it.read() }
    listOf(1).forEach { it.read() }
    forEach { it.read() }
    withTimeout(5) {
      val stored = { it.read() }
      stored()
    }
  }

  suspend fun elements(
    pairs: List<Pair<Int, Int>>,
    broken: List<Int, Int>,
    functions: List<(Int) -> Int>,
    raw: List,
    inner: Set<in Number>,
    outer: List<Int>.Item,
    many: List<Map<Int, Int>>?,
  ) {
    pairs.forEach { it.read() }
    broken.forEach { it.read() }
    functions.forEach { it.read() }
    raw.forEach { it.read() }
    inner.forEach { it.read() }
    outer.forEach { it.read() }
    many.forEach { it.read() }
  }

  suspend fun collections(items: List<Int>, set: kotlin.collections.Set<Int>, text: String) {
    items.map { load() }
    set.map { load() }
    text.map { load() }
    unknown.map { load() }
    map { load() }
    listOf(1).map { load() }
    load().map { load() }
    (0..5).map { load() }
    (a + b).map { load() }
    items.filter { load() }.toList().map { load() }
    items.keys.map { load() }
    items.first.map { load() }
    items.other().map { load() }
    items.toList().toList().toList().toList().toList().toList().map { load() }
    items.toList().toList().toList().toList().toList().toList().toList().map { load() }
  }
}
