import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.AbstractList;
import java.util.List;

class Classes {
  @Immutable(containerOf = {"Z", "Q"})
  static class Missing<T> {}

  @Immutable(containerOf = {"Alpha", "Beta", "Gamma"})
  static class Both<@ImmutableTypeParameter Alpha, @ImmutableTypeParameter Beta, @ImmutableTypeParameter Gamma> {}

  @Immutable
  interface Shape {}

  static class Square implements Shape {
    int side;
    final List<String> parts = null;
  }

  @Immutable
  static abstract class Base extends AbstractList<String> {}

  @Immutable
  record Rec(int a, List<String> b) {}

  @Immutable
  enum E { A, B; int mutable; }

  @Immutable
  @interface Ann { }

  static class Gen<T> {
    @Immutable
    class InnerImm {
      final int x = 1;
      int y() { return hashCode(); }
    }
    @Immutable
    class InnerOuter {
      final int x = 1;
      int y() { return Gen.this.hashCode(); }
    }
  }

  @Immutable(containerOf = "V")
  static class Holder<V> {
    final V value = null;
    final List<V> values = null;
    class Nested {
      final V inner = null;
    }
  }

  @Immutable
  static class Holder2<V> {
    final V value = null;
  }

  void m() {
    @Immutable
    class LocalImm {
      int bad;
    }
    class LocalShape implements Shape {
      final StringBuilder sb = null;
    }
    Shape anon = new Shape() {
      int count;
      final Object o = null;
    };
  }
}
