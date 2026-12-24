package shop

class Counts(val first: Int, val second: Int) {
  // a comment is not code

  /* neither
   * is this */
  override fun overridden() {
    throw IllegalStateException()
  }

  fun thrown(first: Int, second: Int): Int {
    if (first > 1) throw IllegalStateException()
    fun inner() {
      throw IllegalStateException()
    }
    listOf(1).map { throw IllegalStateException() }
    val text = """
      several
      lines $first
    """
    throw IllegalStateException()
  }

  fun expression() = throw IllegalStateException()

  fun jumps() {
    outer@ for (one in 1..2) {
      if (one > 1) continue
      for (two in 1..2) {
        break
      }
      break@outer
    }
    while (true) break
    do {
      continue
    } while (true)
    for (one in 1..2);
    for (one in 1..2) println()
  }

  fun deep() {
    if (first > 1) {
      while (true) {
        when (first) {
          1 -> try {
            run {
              if (first > 1) println() else if (first > 2) println()
            }
          } finally {
            println(run { if (first > 1) println() })
          }
        }
      }
    }
    if (first > 1) 1 else if (first > 2) 2 else 3
  }

  fun calls() {
    listOf(1).forEach {}
    with(first) { let { run({ if (first > 1) println() }) } }
    other { if (first > 1) while (true) println() }
  }
}
