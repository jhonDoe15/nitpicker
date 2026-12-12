import com.google.errorprone.annotations.Immutable;

@Immutable
class Test<E extends Enum<E>> {
  private final E e;

  Test(E e) {
    this.e = e;
  }
}
