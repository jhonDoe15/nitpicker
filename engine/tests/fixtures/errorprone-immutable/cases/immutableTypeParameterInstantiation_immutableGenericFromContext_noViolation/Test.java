import com.google.errorprone.annotations.ImmutableTypeParameter;

class Test<@ImmutableTypeParameter T> {
  A<T> n() {
    return new A<>();
  }
}
