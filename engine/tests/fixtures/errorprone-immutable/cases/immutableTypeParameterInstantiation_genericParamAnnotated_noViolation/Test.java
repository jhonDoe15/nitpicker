import com.google.errorprone.annotations.ImmutableTypeParameter;

class Test {
  <@ImmutableTypeParameter T> A<T> k() {
    return new A<>();
  }
}
