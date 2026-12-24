package shop

class Nameless(private val state: Int) {
  private var total = 0

  fun membership() = state in factory()()

  fun contained() = factory()().contains(state)

  fun chosen() = factory()(1)(state)

  fun update() {
    val next = total + 1
    factory()() {
      total = next
    }
  }
}
