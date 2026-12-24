package p;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Deque;
import java.util.List;
import java.util.Map;

class ReadTwiceThenPinned {
  record Batch(int recordCount, List<String> keys) {}

  record Metric(String name, double value) {}

  interface Metrics {
    Metric getMetric(String name);

    Metric metric(String name);
  }

  interface Topic {
    List<String> configs();

    Batch getFirstBatch();
  }

  void aGetterReadAgain(Topic topic) {
    assertNotNull(topic.getFirstBatch());
    assertEquals(2, topic.getFirstBatch().recordCount());
  }

  void anAccessorWithoutGet(Topic topic) {
    assertNotNull(topic.configs());
    assertEquals(1, topic.configs().size());
  }

  void aCollectionLookup(Map<String, Batch> batches, List<Batch> list, Deque<Batch> queue) {
    assertNotNull(batches.get("orders"));
    assertEquals(2, batches.get("orders").recordCount());

    assertNotNull(list.get(0));
    assertEquals(2, list.get(0).recordCount());

    assertNotNull(queue.peekFirst(), "the batch should still be open");
    assertEquals(2, queue.peekFirst().recordCount(), "both records belong to one batch");
  }

  void aRegistrationCheckedBeforeTheWork(Metrics metrics, Runnable work) {
    assertNotNull(metrics.getMetric("commit-total"));
    assertNotNull(metrics.metric("commit-rate"));

    work.run();

    assertEquals(1.0, metrics.getMetric("commit-total").value());
    assertEquals(0.5, metrics.metric("commit-rate").value());
  }

  void readIntoALocalLater(Topic topic) {
    assertNotNull(topic.getFirstBatch());
    Batch batch = topic.getFirstBatch();
    assertEquals(2, batch.recordCount());
  }

  void aLongerPathOverTheSameRead(Topic topic) {
    assertNotNull(topic.getFirstBatch().keys());
    assertEquals(List.of("a", "b"), topic.getFirstBatch().keys());
  }

  void theTypeIsPinned(Map<String, Object> values) {
    assertNotNull(values.get("limit"));
    assertInstanceOf(Integer.class, values.get("limit"));
  }

  void theSameObjectIsExpected(Map<String, Batch> batches, Batch open) {
    assertNotNull(batches.get("orders"));
    assertSame(open, batches.get("orders"));
  }

  void notEmptyThenPinned(Topic topic, Map<String, Batch> batches) {
    assertFalse(topic.configs().isEmpty());
    assertEquals("ttl", topic.configs().get(0));

    assertTrue(batches.get("orders").keys().size() > 0);
    assertEquals("a", batches.get("orders").keys().get(0));
  }

  void anAssertJCheckReadsItAgain(Topic topic) {
    assertThat(topic.getFirstBatch()).isNotNull();
    assertThat(topic.getFirstBatch().recordCount()).isEqualTo(2);
  }
}
