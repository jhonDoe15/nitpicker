import com.google.errorprone.annotations.ImmutableTypeParameter;

class Test {
  static <@ImmutableTypeParameter T> A<T> l() {
    return new A<>();
  }
}
