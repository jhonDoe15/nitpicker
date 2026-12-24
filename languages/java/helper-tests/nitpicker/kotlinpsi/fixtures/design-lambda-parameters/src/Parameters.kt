package parameters

class Gate {
  fun open() = 1
}

class Item {
  fun use() = 1
}

class Yard {
  val onOpen: (Gate.() -> Unit)? = { open() }
  val onClose: ((Gate) -> Unit)? = { open() }

  fun open() = 2

  fun build(plain: () -> Unit, scoped: Gate.() -> Unit) = this

  fun late(scoped: Gate.() -> Unit, plain: () -> Unit) = this

  fun many(vararg scoped: Gate.() -> Unit, plain: () -> Unit) = this

  fun named() {
    build(scoped = { open() }, plain = { println() })
    build(scoped = { println() }, plain = { open() })
    late(scoped@{ open() }, { println() })
    late((scoped@{ println() })) { open() }
    late(plain = { println() }, scoped = { open() })
    late(scoped = { open() }) { open() }
    many({ open() }, { open() }, plain = { println() })
    many({ println() }, plain = { open() })
  }
}

fun destructured(pair: Pair<List<Item>, Int>) {
  val (one: List<Item>, two) = pair
  one.forEach { it.use() }
  two.forEach { it.use() }
  val (first: Item, second) = Item() to 1
  first.use()
  second.use()
  pair.let { (all: List<Item>, count) -> all.forEach { it.use() } }
  pair.let { (item: Item, count) -> item.use() }
}
