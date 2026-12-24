package callees

class Link {
  fun next() = this
}

fun link(): () -> Link = { Link() }

fun chain() {
  link().(link())().next()
}

fun collected(name: String) {
  if (name in link()("a")) println()
}

fun twice() = link()().next()

enum class Kind { A, B }

fun kinds(kind: Kind) {
  if (kind in link()()) println() else println()
  when (kind) {
    in link()() -> println()
    Kind.A -> println()
    else -> println()
  }
}
