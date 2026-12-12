import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;

abstract class T {
  interface S<T> {}

  interface L<T> {}

  interface A {}

  @Immutable
  interface B extends A {}

  @Immutable
  interface C extends B {}

  abstract <X, Y, Z> void h(S<X> firstType, S<Y> secondType, S<Z> thirdType);

  abstract <@ImmutableTypeParameter E extends A> S<E> f(Class<E> entityClass);

  abstract <T> S<L<T>> g(S<T> element);

  void test() {
    // BUG: Diagnostic contains: the declaration of type 'T.A' is not annotated
    h(f(A.class), g(f(B.class)), g(f(C.class)));
  }
}
