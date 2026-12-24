package shop

import java.util.concurrent.locks.withLock as guarded
import kotlin.concurrent.withLock as held
import kotlin.synchronized as exclusively
import shop.util.withLock
import shop.other.*

class Account(private val lock: Lock) {
  private var balance = 0
  private var version = 0

  fun deposit(amount: Int) {
    exclusively(lock) {
      balance += amount
      version++
      audit()
      this.audit()
      other.audit()
    }
    lock.held { balance = balance - amount }
    held { balance = 1 }
    lock.held(block)
    synchronized(this.lock) { --version }
    synchronized({ 1 }) { 1 }
    synchronized { 1 }
    lock.withLock { balance = 2 }
    audit()
    visible()
    list.forEach(this::audit)
    list.forEach(::visible)
    run { audit() }
    (load())()
  }

  @Synchronized
  fun locked(balance: Int) {
    audit()
    this.balance = this.balance + balance
    this.balance = balance
    this.balance = other.balance
    exclusively(lock) { version = 3 }
  }

  fun explicit() {
    lock.lock()
    val local = 1
    val nested = object : Runnable {
      val inner = 2
    }
    var (first, second) = pair()
    balance = local
    balance -= 1
    this@Account.balance = 1
    other.balance = 1
    items[0] = 1
    items[0]++
    val negative = -balance
    val exact = balance == 1
    other.version++
    this.version--
  }

  var shown: Int
    @Synchronized get() = audit()
    set(value) {
      version = version * 2
    }

  init {
    version = 1
  }

  constructor() : this(ReentrantLock()) {
    version = 2
  }

  private fun audit() = 1

  fun visible() = 2
}

val started = visible()
