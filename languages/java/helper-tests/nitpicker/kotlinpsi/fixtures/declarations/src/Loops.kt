package shop

val early = try {
  val inner = 1
  inner
} finally {
}

fun loops(items: List<Pair<Int, String>>, limit: Int) {
  for (i in 0..limit) {
    println(i)
  }
  for ((number, text: String) in items) {
    println(number)
  }
  for (item: Pair<Int, String> in items) {
    println(item)
  }
  while (System.nanoTime() < limit) {
    tick()
  }
  do {
    tick()
  } while (busy())
  items.forEach { (number, text) -> println(number) }
  items.fold(0, { sum, item -> sum + item.first })
  items.fold(start = 0) { sum, item: Pair<Int, String> -> sum }
  items handle { println(it) }
  items handle (label@{ println(it) })
  val plain = { 1 }
  val more = plain + { 2 }
  val named = fun(value: Int): Int { return value }
  items.sortedWith(fun(a, b) = 0)
  items.map(@Suppress("x") { it })
  run(({ 1 }))
}
