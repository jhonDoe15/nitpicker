package p.review;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.List;
import java.util.Map;

class Arguments {
  record Tp(String topic, int partition) {}

  interface Cache {
    Object get(Object key);
  }

  private Cache cache;

  void builtArgumentsAreCompared(Cache other, int i, List<String> keys) {
    assertNotNull(other.get(new Tp("t", 0)));
    assertEquals("x", other.get(new Tp("t", 0)));
    assertNotNull(other.get(i + 1));
    assertEquals("x", other.get(i + 1));
    assertNotNull(other.get(-1));
    assertEquals("x", other.get(-1));
    assertNotNull(other.get("k" + i));
    assertEquals("x", other.get("k" + i));
    assertNotNull(other.get(keys.size() - 1));
    assertEquals("x", other.get(keys.size() - 1));
  }

  void otherArgumentsAreNotTheSame(Cache other, int i) {
    assertNotNull(other.get(new Tp("t", 0))); // weak
    assertEquals("x", other.get(new Tp("t", 1)));
    assertNotNull(other.get(i + 2)); // weak
    assertEquals("x", other.get(i - 2));
    assertNotNull(other.get(i++)); // weak
    assertEquals("x", other.get(i++));
  }

  void theFieldWithAndWithoutThis() {
    assertNotNull(this.cache.get("a"));
    assertEquals("x", cache.get("a"));
    assertNotNull(cache.get("b"));
    assertEquals("x", this.cache.get("b"));
  }

  void aLocalIsNotTheField(Cache cache) {
    assertNotNull(cache.get("a")); // weak
    assertEquals("x", this.cache.get("a"));
  }

  private Object find(String key) {
    return key;
  }

  void theMethodWithAndWithoutThis() {
    assertNotNull(this.find("a"));
    assertEquals("x", find("a"));
  }
}
