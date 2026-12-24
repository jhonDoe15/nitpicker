package shop

class Base(val name: String)

class Loops(val rows: Rows) : Base("loops") {
  fun loops(orders: List<Order>, run: () -> Unit) {
    for (order in orders) print(order)
    for (index in 0..orders.size) print(index)
    for (index in (0 until 3)) print(index)
    for (tag in (orders.first()).tags.sorted(1, { 2 }).reversed()) print(tag)
    for (row in rows()) print(row)
    for (row in rows().all { it }) print(row)
    while (ready()) print(1)
    orders.forEach { print(it) }
    orders.forEach({ print(it) })
    orders.forEach(({ print(it) }))
    orders.forEach marked@{ print(it) }
    orders.forEach @Fast { print(it) }
    run { fail("a") }
    listOf({ print(1) })
    val kept = { print(1) }
    orders.map { it }.let(run)
    Wrapped({ 1 }, { 2 }).start()
  }
}

class Wrapped(a: () -> Int, b: () -> Int) : Pair({ 1 })
