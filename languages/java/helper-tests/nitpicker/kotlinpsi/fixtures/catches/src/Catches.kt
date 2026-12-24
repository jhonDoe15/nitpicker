package shop

import org.junit.Assert.fail

suspend fun load(client: Client, log: Log, logger: Log, sink: Sink, flag: Boolean) {
  try { client.get() } catch (e: Exception) { log.warn("a", e) }
  try { client.get() } catch (e: Exception) { logger.at.warn(e) }
  try { client.get() } catch (e: Exception) { client.warn(e) }
  try { client.get() } catch (e: Exception) { warn(e) }
  try { client.get() } catch (e: Exception) { sink.accept(e) }
  try { client.get() } catch (e: Exception) { sink.accept((e)) }
  try { client.get() } catch (e: Exception) { sink.accept(1, "e") }
  try { client.get() } catch (e: Exception) { log.warn(describe(e)) }
  try { client.get() } catch (e: Exception) { client.wrap(describe(e)) }
  try { client.get() } catch (e: Exception) { println(e) }
  try { client.get() } catch (e: Exception) { format(e) }
  try { client.get() } catch (e: Exception) { System.out.println(e) }
  try { client.get() } catch (e: Exception) { other.println(e) }
  try { client.get() } catch (e: Exception) { e.printStackTrace() }
  try { client.get() } catch (e: Exception) { throw e }
  try { client.get() } catch (e: Exception) { ensureActive() }
  try { client.get() } catch (e: Exception) { Thread.currentThread().interrupt() }
  try { client.get() } catch (e: Exception) { java.lang.Thread.currentThread().interrupt() }
  try { client.get() } catch (e: Exception) { currentThread().interrupt() }
  try { client.get() } catch (e: Exception) { other.currentThread().interrupt() }
  try { client.get() } catch (e: Exception) { Thread.currentThread(1).interrupt() }
  try { client.get() } catch (e: Exception) { worker.interrupt() }
  try { client.get() } catch (e: Exception) { worker().interrupt() }
  try { client.get() } catch (e: Exception) { worker.interrupt(1) }
  try { client.get() } catch (e: Exception) { interrupt() }
  try { client.get() } catch (e: Exception) { this.interrupt() }
  try { client.get() } catch (e: Exception) { fail("a") }
}

suspend fun flows(client: Client, items: List<Int>, flag: Boolean) {
  try { client.get() } catch (e: Exception) { if (e is CancellationException) throw e; print(1) }
  try { client.get() } catch (e: Exception) { if (!(e !is CancellationException)) throw e else print(1) }
  try { client.get() } catch (e: Exception) { if (other is CancellationException) throw e }
  try { client.get() } catch (e: Exception) { if (!isActive) throw e }
  try { client.get() } catch (e: Exception) { if (scope.isActive) print(1) else throw e }
  try { client.get() } catch (e: Exception) { if (-count == 1) throw e }
  try { client.get() } catch (e: Exception) { if (flag) print(1) else print(2) }
  try { client.get() } catch (e: Exception) { if (flag); }
  try { client.get() } catch (e: Exception) { if (-flag) throw e }
  try { client.get() } catch (e: Exception) { if (flag) return else return }
  try { client.get() } catch (e: Exception) { if (flag) return else print(1) }
  try { client.get() } catch (e: Exception) { if (flag) throw e else return }
  try { client.get() } catch (e: Exception) { if (flag) print(1) else return }
  try { client.get() } catch (e: Exception) { if (error("x")) print(1) }
  try { client.get() } catch (e: Exception) { when (e) { is CancellationException -> throw e; else -> print(1) } }
  try { client.get() } catch (e: Exception) { when (e) { other -> throw e; else -> print(1) } }
  try { client.get() } catch (e: Exception) { when { e is CancellationException -> throw e } }
  try { client.get() } catch (e: Exception) { when { flag -> throw e; else -> throw e } }
  try { client.get() } catch (e: Exception) { when (error("x")) { else -> print(1) } }
  try { client.get() } catch (e: Exception) { when (flag) { true -> print(1); in items -> print(1) } }
  try { client.get() } catch (e: Exception) { when (flag) { is Boolean -> throw e; else -> print(1) } }
  try { client.get() } catch (e: Exception) { do { throw e } while (flag) }
  try { client.get() } catch (e: Exception) { do { break } while (flag) }
  try { client.get() } catch (e: Exception) { do while (flag) }
  try { client.get() } catch (e: Exception) { while (flag) { throw e } }
  try { client.get() } catch (e: Exception) { for (item in items) { return } }
  try { client.get() } catch (e: Exception) { for (item in items) { items.map { return@map 1 } } }
  try { client.get() } catch (e: Exception) { return }
  try { client.get() } catch (e: Exception) { return error("x") }
  try { client.get() } catch (e: Exception) { run { return@run } }
  try { client.get() } catch (e: Exception) { run { return } }
  try { client.get() } catch (e: Exception) { run { throw e } }
  try { client.get() } catch (e: Exception) { run({ throw e }) }
  try { client.get() } catch (e: Exception) { withContext(e) { print(1) } }
  try { client.get() } catch (e: Exception) { later { throw e } }
  try { client.get() } catch (e: Exception) { val a = run { throw e } }
  try { client.get() } catch (e: Exception) { val a = run { 1 } }
  try { client.get() } catch (e: Exception) { val a = flag && error("x") }
  try { client.get() } catch (e: Exception) { val a = flag || error("x") }
  try { client.get() } catch (e: Exception) { val a = flag ?: error("x") }
  try { client.get() } catch (e: Exception) { val a = error("x") ?: flag }
  try { client.get() } catch (e: Exception) { val a = flag + error("x") }
  try { client.get() } catch (e: Exception) { client?.send(error("x")) }
  try { client.get() } catch (e: Exception) { error("x")?.send(1) }
  try { client.get() } catch (e: Exception) { fun inner() { throw e } }
  try { client.get() } catch (e: Exception) { val a = object : Runnable { val b = error("x") } }
  try { client.get() } catch (e: Exception) { class Local { val b = error("x") } }
  try { client.get() } catch (e: Exception) { val a = if (flag) throw e else throw e }
  try { client.get() } catch (e: Exception) { val a = if (flag) throw e else 1 }
  try { client.get() } catch (e: Exception) { val a = 1 + do { throw e } while (flag) }
  try { client.get() } catch (e: Exception) { print(1 + while (flag) { throw e }) }
  try { client.get() } catch (e: Exception) { try { throw e } catch (f: Exception) { print(f) } }
  try { client.get() } catch (e: Exception) { try { print(1) } finally { throw e } }
  try { client.get() } catch (e: Exception) { try { throw e } finally { print(1) } }
  try { client.get() } catch (e: Exception) { (throw e) }
  try { client.get() } catch (e: Exception) { marked@ { throw e } }
  try { client.get() } catch (e: Exception) { @Suppress("a") throw e }
  try { client.get() } catch (e: Exception) { print(1) } finally { throw IllegalStateException() }
  try { client.get() } catch (e: Exception) { print(1) } finally { return }
  try { client.get() } catch (e: Exception) { print(1) } finally { sink.accept(e) }
  try { client.get() } catch (e: Exception) { throw e } finally { print(1) }
  for (item in items) {
    try { client.get() } catch (e: Exception) { continue }
    try { client.get() } catch (e: Exception) { break }
  }
  outer@ for (item in items) {
    try { client.get() } catch (e: Exception) { do { continue@outer } while (flag) }
  }
}

fun blocking(client: Client, scope: Scope, items: List<Int>) {
  scope.launch { try { client.get() } catch (e: Exception) { print(1) } }
  scope.launch { items.forEach { try { client.get() } catch (e: Exception) { print(1) } } }
  scope.later { try { client.get() } catch (e: Exception) { print(1) } }
  val kept = { try { client.get() } catch (e: Exception) { print(1) } }
  val held = fun() { try { client.get() } catch (e: Exception) { print(1) } }
}

class Worker : Base(), Thread() {
  val size: Int
    get() = try { 1 } catch (e: Exception) { interrupt(); 2 }

  init {
    try { start() } catch (e: Exception) { this.interrupt() }
  }

  fun work(): Unit = try { start() } catch (e: InterruptedException) { interrupt() }
}

class Plain(base: Base) : Base by base {
  fun work() {
    try { start() } catch (e: InterruptedException) { interrupt() }
  }
}

val top = try { start() } catch (e: Exception) { print(1) } finally { sink.accept(e) }
