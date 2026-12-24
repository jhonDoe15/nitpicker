package shop

class CallsTest {
  val size: Int
    get() = 1

  fun checks(orders: List<Order>) {
    for (order in orders) print(order)
    orders.forEach { print(it) }
  }
}
