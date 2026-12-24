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
}
