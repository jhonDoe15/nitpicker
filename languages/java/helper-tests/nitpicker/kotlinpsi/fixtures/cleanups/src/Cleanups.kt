package shop

import kotlin.coroutines.cancellation.CancellationException as Cancelled
import kotlinx.coroutines.NonCancellable as Shielded

class Files(private val store: Store<String>, plain: Plain) {
  private val made = Channel(1)
  private var bare = 1
  private val vague by lazy { open() }

  suspend fun all(input: Input?, items: List<Item>) {
    val opened = open()
    val local: Lock = lock()
    try {
      work()
    } catch (e: Cancelled) {
      store.save(1)
      throw e
    } catch (e: kotlinx.coroutines.CancellationException) {
      undo()
    } catch (e: IOException) {
      ignored()
    } finally {
      this.close()
      this.store.close()
      this.made.close()
      store.close()
      made.close(cause = null)
      bare.close()
      vague.close()
      plain.close()
      missing.close()
      input?.close()
      opened.close()
      local.unlock()
      open().close()
      service.find().close()
      "text".trim()
      withContext(Dispatchers.IO) { hidden() }
      withContext()
      withContext(Shielded) { covered() }
      withContext(Shielded)
      items.forEach { it.close() }
      items.schedule { deep() }
      for (item in items) {
        item.close()
      }
      for (item: Item in items) item.free()
      if (ready) flush(sync())
      val handler = { late() }
      fun nested() = inner()
      val after = 1
      after.close()
      later.close()
      val later = 2
    }
    try {
      withTimeout(5) { work() }
    } catch (e: CancellationException) {
      undone()
    }
    try {
      work()
    } finally {
      try {
        again()
      } finally {
        twice()
      }
    }
    try {
      work()
    } finally {
      (load())().close()
      (load())()
    }
    withContext(Shielded) {
      try {
        work()
      } finally {
        safe()
      }
    }
    run {
      try {
        work()
      } finally {
        open.close()
      }
    }
    val task = {
      try {
        work()
      } finally {
        closed()
      }
    }
  }

  fun shielded() = withContext(Shielded) { work() }

  fun shieldedReturn(): Int {
    return (withContext(Shielded + job) { work() })
  }

  fun shieldedExpression(): Unit = return withContext(Shielded) { work() }

  fun forwardedReturn(): Unit = return work()

  fun unshielded() = withContext(Dispatchers.IO) { work() }

  fun shieldedLater() {
    prepare()
    withContext(Shielded) { work() }
  }

  fun elsewhere() = other(Shielded) { work() }

  init {
    try {
      work()
    } finally {
      close()
    }
  }
}

val shared: Shared = Shared()
val ready = try {
  work()
} finally {
  shared.close()
}

val lazyHolder by lazy {
  val inner = try {
    work()
  } catch (e: java.lang.Exception) {
    handle(e)
  }
  inner
}
