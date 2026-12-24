package shop

class Shop(private val till: Till) {
  fun sell(count: Int) = till.add(count)

  internal fun close() = till.add(0)

  protected fun reopen() = till.add(1)

  private fun total() = till.sum
}

class Till {
  var sum = 0
    private set

  fun add(count: Int) {
    sum += count
  }
}

internal class Ledger(val shop: Shop) {
  fun note(count: Int) = shop.sell(count)
}

private class Drawer(val till: Till)

fun open(till: Till) = Shop(till)

private fun hidden(till: Till) = till.sum

fun main() = Shop(Till()).sell(1)
