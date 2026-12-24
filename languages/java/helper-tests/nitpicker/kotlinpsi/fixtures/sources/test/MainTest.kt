package shop

import org.junit.jupiter.api.Test

class MainTest {
  @Test
  fun totals() {
    check(Main().total(listOf(1, 2)) == 3)
  }
}
