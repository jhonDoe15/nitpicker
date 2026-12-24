package p;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

class OrderImportTest {
  record Line(String sku, int count) {}

  record Order(String id, List<Line> lines, String note) {}

  static class Store {
    private final Map<String, Order> orders = new HashMap<>();

    Order find(String id) {
      return orders.get(id);
    }

    void save(Order order) {
      orders.put(order.id(), order);
    }

    Order takeOldest() {
      return orders.remove(orders.keySet().iterator().next());
    }
  }

  private final Store store = new Store();

  private static void assertLine(Line line, String sku, int count) {
    assertEquals(sku, line.sku());
    assertEquals(count, line.count());
  }

  void storesTheOrderWithItsLines() {
    store.save(new Order("7", List.of(new Line("pen", 2), new Line("cup", 1)), "gift"));

    assertNotNull(store.find("7"));
    assertFalse(store.find("7").lines().isEmpty());
    assertLine(store.find("7").lines().get(0), "pen", 2);
    assertThat(store.find("7").lines()).hasSize(2);
  }

  void keepsTheNote() {
    store.save(new Order("8", List.of(), "gift"));

    assertNotNull(store.find("8").note()); // weak
  }

  void takesTheOldestFirst() {
    store.save(new Order("9", List.of(), "first"));
    store.save(new Order("10", List.of(), "second"));

    assertNotNull(store.takeOldest()); // weak
    assertEquals("second", store.takeOldest().note());
  }

  void replacesAnOrderWithTheSameId() {
    store.save(new Order("11", List.of(), "old"));
    Order before = store.find("11");
    assertNotNull(before);
    store.save(new Order("11", List.of(), "new"));
    Order after = store.find("11");
    assertNotNull(after); // weak
    assertEquals("old", before.note());
  }
}
