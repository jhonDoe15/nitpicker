import com.google.errorprone.annotations.Immutable;

@Immutable
class MutableLeak {
  private static class Mutable {
    int mutableInt;
  }

  private final X<Mutable> bad = new Test<Mutable>();
}
