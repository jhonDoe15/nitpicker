import java.util.Set;
import org.junit.jupiter.api.Test;

class SetTest {
  @Test
  void testToArray() {
    Set<String> set = Set.of("z");
    set.toArray(new String[2]);
  }

  @Test
  void names() {
    Set<String> set = Set.of("z");
    set.toArray(new String[2]);
  }

  String[] toArrayOf(Set<String> set) {
    return set.toArray(new String[2]);
  }
}
