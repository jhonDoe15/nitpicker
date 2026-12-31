package cap;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.Collections;
import java.util.List;
import java.util.Optional;
import java.util.function.Consumer;

@CheckReturnValue
class Members<T> {
  Member<T> add(String name) {
    return new Member<>();
  }

  <V> Member<V> from(V value) {
    return new Member<>();
  }

  static <T> void of(Consumer<Members<T>> members) {}

  static class Member<T> {
    void usingMembers(Consumer<Members<T>> members) {}
  }

  static void use() {
    Members.of((members) -> members.from(Collections.emptyMap()).usingMembers((mapMembers) -> mapMembers.add("test")));
  }

    static class Base {
        Base add(int value) {
            return this;
        }
    }

    static void references(List<? extends Base> p) {
        p.stream().map(Optional::of).forEach(o -> o.get().add(1));
    }
}

@CheckReturnValue
abstract class SelfTyped<B extends SelfTyped<B>> {
    abstract B name(String name);

    static <T extends SelfTyped<T>> void fill(T builder) {
        builder.name("x");
    }
}
