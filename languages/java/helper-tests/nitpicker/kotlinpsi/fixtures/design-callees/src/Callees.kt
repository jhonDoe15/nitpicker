package callees

class Link {
  fun next() = this
}

fun link(): () -> Link = { Link() }

fun chain() {
  link().(link())().next()
}

fun twice() = link()().next()
