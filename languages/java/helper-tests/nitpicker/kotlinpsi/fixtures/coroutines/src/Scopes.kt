package shop

import java.io.File
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.produce
import kotlinx.coroutines.flow.callbackFlow as events
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext as within
import kotlinx.coroutines.withTimeout as limited
import other.withTimeoutOrNull as unlimited
import other.flow as others

val top = runBlocking { load() }

suspend fun contexts(io: CoroutineDispatcher, name: CoroutineName, job: kotlinx.coroutines.Job?) {
  load()
  withContext(Dispatchers.IO) { offloaded() }
  withContext(Dispatchers.Default) { shared() }
  withContext(Dispatchers.Main.immediate) { shared() }
  withContext(Dispatchers.IO.limitedParallelism(1)) { offloaded() }
  withContext(Dispatchers.Default.limitedParallelism(1)) { shared() }
  withContext(dispatchers.immediate) { offloaded() }
  withContext(pools.IO) { offloaded() }
  withContext(pools.main.IO) { offloaded() }
  withContext(io) { offloaded() }
  withContext(name) { kept() }
  withContext(job) { kept() }
  withContext(NonCancellable) { kept() }
  withContext(CoroutineName("a")) { kept() }
  withContext(executor()) { offloaded() }
  withContext(NonCancellable + (Dispatchers.Default + CoroutineName("a"))) { shared() }
  withContext(Dispatchers.Default + Dispatchers.IO) { offloaded() }
  withContext(io - name) { offloaded() }
  withContext(block = { kept() }, context = Dispatchers.Main) { shared() }
  withContext({ kept() })
  withContext(start = 1) { kept() }
  withContext { kept() }
  runInterruptible { offloaded() }
  runInterruptible(Dispatchers.Default) { offloaded() }
  coroutineScope { kept() }
  within(Dispatchers.IO) { unknown() }
  withTimeout(5) l@{ kept() }
  withTimeout(5) @Marked { kept() }
  callback { unknown() }
  callback(5, { unknown() })
  scope.let { kept() }
  object : Parent({ unknown() }) {}
  val stored = { unknown() }
  fun plain() = unknown()
  suspend fun inner() = kept()
}

suspend fun launched(scope: CoroutineScope) = coroutineScope {
  launch { kept() }
  async(Dispatchers.IO) { offloaded() }
  produce(Dispatchers.Default) { shared() }
  scope.launch { unknown() }
  scope.launch(Dispatchers.Default) { shared() }
}

fun builders(scope: CoroutineScope) {
  launch { unknown() }
  coroutineScope { unknown() }
  withContext(NonCancellable) { unknown() }
  scope.async(Dispatchers.Main) { shared() }
  flow { shared() }
  events { shared() }
  others { unknown() }
  callbackFlow { unknown() }
  scope.flow { unknown() }
  flow { shared() }.map { it }
  flow { offloaded() }.map { it }.flowOn(Dispatchers.IO)
  flow { shared() }.flowOn(NonCancellable).flowOn(Dispatchers.Main)
  flow { shared() }.size.flowOn(NonCancellable)
  scope.each(flow { shared() })
}

class Store(private val file: File) {
  init {
    load()
    launch(Dispatchers.Main) { shared() }
  }

  constructor(path: String) : this(File(path)) {
    launch(Dispatchers.Main) { shared() }
  }

  val size: Int
    get() = runBlocking(Dispatchers.Main) { shared() }

  val later = scope.launch(Dispatchers.Main) { shared() }

  companion object {
    suspend fun open() = load()
  }

  object Named {
    suspend fun open() = load()
  }

  class Nested {
    suspend fun open() = object : Runnable {
      suspend fun run() = load()
      override fun close() = load()
    }
  }
}
