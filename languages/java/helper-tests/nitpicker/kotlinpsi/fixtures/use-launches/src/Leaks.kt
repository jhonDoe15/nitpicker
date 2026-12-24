package shop

import kotlinx.coroutines.launch as start

class Scoped : CoroutineScope {
  fun member(file: File) {
    file.use { launch { it.read() } }
    fun local() {
      file.use { launch { it.read() } }
    }
  }
}

class Holder(private val scope: CoroutineScope) : Closeable {
  fun member(file: File, outer: CoroutineScope) {
    file.use { launch { it.read() } }
    file.use { scope.launch { it.read() } }
    file.use { this.scope.launch { it.read() } }
    file.use { this.launch { it.read() } }
    file.use { outer.start { file.read() } }
    file.use { unknown.launch { it.read() } }
    file.use { scopes().launch { it.read() } }
    file.use {
      val inner = CoroutineScope(job)
      inner.launch { it.read() }
    }
    open(file).use { stream -> scope.async { stream.read() } }
    open(file).use { _ -> scope.async { stream.read() } }
    open(file).use { (a, b) -> scope.async { a.read() } }
    open(file).use { a, b -> scope.async { a.read() } }
    use { scope.launch { it.read() } }
    file.use({ scope.launch { it.read() } })
    file.use(reader)
    file.use {
      scope.launch { val it = 1; it.read() }
      scope.launch { items.forEach { it.read() } }
      scope.launch { items.forEach { file -> file.read() } }
      scope.launch { other.file.read(); send(file = 1) }
      scope.launch { println(1) }
      scope.launch(context)
      scope.launch({ first() }) { it.read() }
      scope.produce { it.read() }
    }
    file.use {
      items.forEach { scope.launch { file.read() } }
      items.schedule { scope.launch { file.read() } }
      println(scope.launch { file.read() })
      val later = { scope.launch { file.read() } }
      fun nested() = scope.launch { file.read() }
    }
  }
}

class Boundaries(val file: File) {
  constructor() : this(open()) {
    file.use { launch { it.read() } }
  }

  val read: Unit
    get() = file.use { launch { it.read() } }
}

fun CoroutineScope.extension(file: File) {
  file.use { coroutineScope { items.forEach { launch { file.read() } } } }
  file.use { launch { it.read() } }
  file.use { coroutineScope { launch { it.read() } } }
  file.use { coroutineScope { this.launch { it.read() } } }
  file.use { coroutineScope { this@extension.launch { it.read() } } }
  file.use { coroutineScope { global.launch { it.read() } } }
}

fun File.other() {
  use { launch { it.read() } }
}

fun plain(file: File) {
  file.use { launch { it.read() } }
  runBlocking { file.use { launch { it.read() } } }
  launch { items.forEach { file.use { launch { it.read() } } } }
  items.schedule { file.use { launch { it.read() } } }
  val later = { file.use { launch { it.read() } } }
}

val top = file.use { launch { it.read() } }
