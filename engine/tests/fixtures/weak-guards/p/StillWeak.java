package p;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Queue;
import java.util.concurrent.atomic.AtomicReference;

class StillWeak {
  record Batch(int recordCount, List<String> keys) {}

  interface Pool {
    Batch poll();

    Batch createBatch();

    Batch getAndRemove();

    Batch find(String topic);

    Batch run();
  }

  void nothingPinsTheRead(Map<String, Batch> batches, Pool pool) {
    assertNotNull(batches.get("orders")); // weak
    assertNotNull(pool.find("orders")); // weak
    assertFalse(pool.find("bills").keys().isEmpty()); // weak
  }

  void eachCallGivesAnotherValue(Pool pool, Queue<Batch> queue, Iterator<Batch> iterator) {
    assertNotNull(pool.poll()); // weak
    assertEquals(2, pool.poll().recordCount());

    assertNotNull(pool.createBatch()); // weak
    assertEquals(2, pool.createBatch().recordCount());

    assertNotNull(pool.getAndRemove()); // weak
    assertEquals(2, pool.getAndRemove().recordCount());

    assertNotNull(queue.remove()); // weak
    assertEquals(2, queue.remove().recordCount());

    assertNotNull(iterator.next()); // weak
    assertEquals(2, iterator.next().recordCount());

    assertNotNull(pool.run()); // weak
    assertEquals(2, pool.run().recordCount());
  }

  void anotherKeyIsPinned(Map<String, Batch> batches, List<Batch> list) {
    assertNotNull(batches.get("orders")); // weak
    assertEquals(2, batches.get("bills").recordCount());

    assertNotNull(list.get(0)); // weak
    assertEquals(2, list.get(1).recordCount());
  }

  void anotherReceiverIsPinned(Pool left, Pool right) {
    assertNotNull(left.find("orders")); // weak
    assertEquals(2, right.find("orders").recordCount());
  }

  void theReceiverIsReplaced(Pool given, Pool other) {
    Pool pool = given;
    assertNotNull(pool.find("orders")); // weak
    pool = other;
    assertEquals(2, pool.find("orders").recordCount());
  }

  void theKeyIsReplaced(Map<String, Batch> batches) {
    String topic = "orders";
    assertNotNull(batches.get(topic)); // weak
    topic = "bills";
    assertEquals(2, batches.get(topic).recordCount());
  }

  void theLaterCheckIsWeakToo(Map<String, Batch> batches) {
    assertNotNull(batches.get("orders")); // weak
    assertNotNull(batches.get("orders").keys()); // weak
    assertThat(batches.get("orders").keys()).isNotEmpty(); // weak
  }

  void theLaterCheckComparesItWithItself(Map<String, Batch> batches) {
    assertNotNull(batches.get("orders")); // weak
    assertEquals(batches.get("orders"), batches.get("orders"));
  }

  void theLaterCheckRunsOnlySometimes(Map<String, Batch> batches, boolean strict) {
    assertNotNull(batches.get("orders")); // weak
    if (strict) {
      assertEquals(2, batches.get("orders").recordCount());
    }
  }

  void theExactCheckIsInAnotherTest(Map<String, Batch> batches) {
    assertNotNull(batches.get("orders")); // weak
  }

  void theExactCheckOfTheOtherTest(Map<String, Batch> batches) {
    assertEquals(2, batches.get("orders").recordCount());
  }

  void onlyTheMessageNamesIt(AtomicReference<Batch> last) {
    assertNotNull(last.get()); // weak
    assertEquals(2, 1 + 1, "last was " + last.get());
  }
}
