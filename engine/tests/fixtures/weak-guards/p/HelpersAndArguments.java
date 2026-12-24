package p;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

class HelpersAndArguments {
  record Batch(List<String> keys) {}

  interface Cache {
    Batch find(Class<?> type);

    Batch get(int slot);

    List<String> names();
  }

  private void assertSameKeys(List<String> expected, Batch batch) {
    List<String> sorted = batch.keys().stream().sorted().collect(Collectors.toList());
    assertEquals(expected, sorted);
  }

  void theHelperPinsACopyOfItsParameter(Map<String, Batch> batches) {
    assertNotNull(batches.get("orders"));
    assertSameKeys(List.of("a"), batches.get("orders"));
  }

  void aClassLiteralIsTheSameArgument(Cache cache) {
    assertNotNull(cache.find(String.class));
    assertEquals(1, cache.find(String.class).keys().size());
  }

  void anotherClassLiteralIsNot(Cache cache) {
    assertNotNull(cache.find(String.class)); // weak
    assertEquals(1, cache.find(Integer.class).keys().size());
  }

  void theArgumentMovedOn(Cache cache) {
    int slot = 0;
    assertNotNull(cache.get(slot)); // weak
    slot++;
    assertEquals(1, cache.get(slot).keys().size());
  }

  void aLoopLeavesTheSizeOpen(Cache cache) {
    assertNotNull(cache.names()); // weak
    for (String name : cache.names()) {
      assertEquals("a", name);
    }
  }

  void aPresenceCheckPinsNothing(Map<String, Batch> batches) {
    assertNotNull(batches.get("orders")); // weak
    java.util.Objects.requireNonNull(batches.get("orders"));
  }
}
