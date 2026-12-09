import com.google.errorprone.annotations.Immutable;

@Immutable
class B {
  private final A<?> a;

  public B(A<?> a) {
    this.a = a;
  }
}
