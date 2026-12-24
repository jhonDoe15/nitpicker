package shop

import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutorService
import java.util.concurrent.Future
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeUnit.SECONDS
import java.util.concurrent.TimeoutException

val early = try { shared.get(1, SECONDS) } catch (failure: TimeoutException) { null }

class Prices(private val workers: ExecutorService, private val pending: Future<Int>) {
  private var last = 0

  init {
    try {
      pending.get(1, SECONDS)
    } catch (failure: TimeoutException) {
      pending.cancel(true)
    }
  }

  val latest: Int
    get() = try {
      this.pending.get(1, TimeUnit.SECONDS)
    } catch (failure: java.util.concurrent.TimeoutException) {
      last
    }

  fun submitted(): Int {
    val task = workers.submit { load() }
    try {
      return task.get(5, TimeUnit.SECONDS)
    } catch (failure: IllegalStateException) {
      return 0
    } catch (failure: TimeoutException) {
      task.cancel(true)
      record(1, task)
      later { throw failure }
      throw failure
    }
  }

  fun started(): Int {
    val task = FutureTask { load() }
    val worker = Thread(task)
    val other = Thread(work)
    val third = Worker(task)
    val fourth = worker
    worker.start()
    this.workers.execute(task)
    workers.execute(other)
    execute(task)
    try {
      return task.get(5, (TimeUnit.SECONDS))
    } catch (failure: TimeoutException) {
      worker.interrupt()
      workers.shutdownNow()
      interrupt()
      stop(task)
      throw failure
    }
  }

  fun chained(): Int {
    val source = CompletableFuture.supplyAsync({ load() }, workers)
    val step = source.thenApply { it }.thenApply { it }
    val unset: Future<Int>
    try {
      try {
        source.get(limit(), unit())
        source.thenApply { it }.get(1, TimeUnit.valueOf("SECONDS"))
        (step).get(1, 2)
        unset.get(1, SECONDS)
        CompletableFuture.supplyAsync({ load() }, workers).get(1, SECONDS)
        CompletableFuture.supplyAsync({ load() }).get(1, SECONDS)
        workers.submit { load() }.get(1, SECONDS)
        holder.task.get(1, SECONDS)
        create().get(1, SECONDS)
      } catch (failure: IllegalStateException) {
        source.get(1, SECONDS)
      }
    } catch (failure: TimeoutException) {
      this.holder.task.cancel(true)
      a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.cancel(false)
      a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.s.t.u.v.get(1, SECONDS)
      a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.s.t.u.v.orTimeout(1, SECONDS)
    }
    try {
      pending.get(1, SECONDS)
      map.get("a")
      map.get("a", 1)
      get(1, SECONDS)
    } finally {
      pending.get(1, SECONDS)
    }
    try {
      run { pending.get(1, SECONDS) }
      fun inner() = pending.get(1, SECONDS)
      object : Runnable {
        val first = pending.get(1, SECONDS)
      }
    } catch (failure: TimeoutException) {
      fun fail() { throw failure }
      object { val thrown = failure }
      fail()
    } finally {
      pending.get(1, SECONDS)
    }
    return 0
  }
}

fun limited(source: CompletableFuture<Int>) {
  source.orTimeout(1, SECONDS)
  source.thenApply { it }.completeOnTimeout(0, 1, SECONDS)
  orTimeout(1, SECONDS)
}

val limited = CompletableFuture.supplyAsync { 1 }.orTimeout(1, SECONDS)

val loose = shared.get(1, SECONDS)
