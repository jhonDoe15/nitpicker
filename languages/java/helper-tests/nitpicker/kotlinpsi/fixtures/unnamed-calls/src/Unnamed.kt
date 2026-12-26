package shop

suspend fun load(scope: CoroutineScope, factory: () -> () -> Unit) {
  val price = scope.async { 1 }
  withTimeout(5) {
    price.await()
    factory()()
    factory()().awaitAll()
    scope.(factory())()
  }
  scope.(factory())()
  withContext(factory()()) { price.await() }
  factory()().map { price.await() }
}

val made = factory()() { price.await() }

val passed = keep(factory()())

val chained = factory()().size

fun keep(value: Int) = value

class Unnamed {
  val field = factory()

  companion object {
    val made = factory()()
  }
}
