package shop

import kotlinx.coroutines.*
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull as within
import kotlinx.coroutines.launch as start

val before = withTimeout(5) { early.await() }

class Orders(private val scope: CoroutineScope) {
  suspend fun joined() {
    val price = scope.async { load() }
    val stock = async { load() }
    val plain = price
    val held = holder.job
    val unset: Job
    val job = scope.start { load() }
    withTimeout(5) {
      price.await()
      price.await()
      stock.join()
      plain.join()
      held.join()
      unset.join()
      unknown.join()
      holder.job.join()
      join()
      price.cancel()
      val late = scope.async { load() }
      late.await()
    }
    val after = scope.async { load() }
    within(5) { after.join() }
    withTimeoutOrNull(5) l@{ job.join() }
    withTimeout(5, { stock.await() })
    withTimeout(5, block)
    withTimeout(5) { load() }
  }

  suspend fun grouped() {
    val first = scope.async { load() }
    val second = scope.async { load() }
    withTimeout(5) {
      awaitAll(first, second, scope.async { load() })
      listOf(first, second).awaitAll()
      others(first).awaitAll()
      jobs.joinAll()
    }
    second.cancelAndJoin()
    scope.coroutineContext.cancelChildren()
    withTimeout(5) {
      jobs.forEach { job -> job.join() }
      val end = { job -> job.join() }
      end(first)
    }
  }
}
