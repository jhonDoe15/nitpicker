package references

val handlers = mapOf("a" to ::handle, "b" to Actions::run, "c" to instance::run, "d" to ::Actions)
val direct = ::handle
var changing = listOf(::handle)
val lazily by lazy { listOf(::handle, ::missing) }
val called = make(handle())
val String.extension get() = 1
val none: Int
  get() = 1
val instance = Actions()
val unlisted = Mode.Fast::toString

fun handle() = handlers

fun make(value: Any) = handlers[value]

fun overloaded() = 1

fun overloaded(size: Int) = 2

fun Actions() = 1

class Actions {
  val inside = listOf(::run)

  fun run() {}

  fun refer(other: Mystery) {
    ::handle
    ::run
    this::run
    other::run
    ::overloaded
    ::Plain
    ::Contract
    ::Several
    Actions::missing
    fun handle() {}
    ::handle
    handlers
    changing
    lazily
    inside
    table
    Actions.table
    References.kept
    References.kept
    val anonymous = object : Runnable {
      val x = ::handle
    }
  }

  companion object {
    val table = listOf(::handle)
  }
}

object References {
  val kept = listOf(::handle)
  val used = References.kept
}

class Plain(val size: Int)

interface Contract

class Several(val size: Int) {
  constructor() : this(1)
}

sealed class Mode {
  object Fast : Mode()
}

fun outer(size: Int) {
  handlers.size
  if (size > 1) {
    fun other() {}
    ::make
  }
  ::size
}
