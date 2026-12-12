import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;

@Immutable
class Test<@ImmutableTypeParameter T> {
  <@ImmutableTypeParameter T> T f(T t) {
    return t;
  }

  <@ImmutableTypeParameter T> void g(T a, T b) {}

  @Immutable
  interface I {}

  void test(I i) {
    g(f(i), f(i));
  }
}
