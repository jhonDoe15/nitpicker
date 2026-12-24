package shop

import kotlinx.coroutines.withTimeout as limited
import other.withTimeoutOrNull as unlimited

suspend fun loops(items: List<Int>, from: Int) {
  withTimeout(5) {}
  withTimeout(5, { load() })
  unlimited(5) { load() }
  limited(5) {
    while (from > 0) load()
    do {
      load()
    } while (from > 0)
    for (item in items) send(item)
    for (item in load()) send(item)
    for (index in items.indices) send(index)
    for (index in items.size) send(index)
    for (index in 0..from) send(index)
    for (index in 0..<from) send(index)
    for (index in 0 until from step 2) send(index)
    for (index in from downTo 0) send(index)
    for (index in from + 1) send(index)
    fun skipped() = hidden()
    object : Runnable {
      override fun run() = hidden()
    }
    first(second(third()), fourth()).fifth
  }
}
