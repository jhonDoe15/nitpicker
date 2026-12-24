package shop

import java.lang.Thread.sleep
import java.lang.Thread.sleep as pause
import kotlinx.coroutines.delay
import org.awaitility.Awaitility.*

class WaitsTest {
  fun waits(worker: Thread) {
    sleep(10)
    pause(20)
    Thread.sleep(30)
    worker.join()
    val done = await().atMost(5).until { ready() }
    await().pollDelay(1).until(ready)
    delay(1).also { it }
    delay(1).value
    until({ ready() }, 3)
    first.until(1) + 2
    println(1)
    val same = state == 1 || state == 2
    val listed = state in listOf(1, 2)
    val found = when (state) {
      1 -> true
      else -> false
    }
    listOf(1).contains(state)
  }
}
