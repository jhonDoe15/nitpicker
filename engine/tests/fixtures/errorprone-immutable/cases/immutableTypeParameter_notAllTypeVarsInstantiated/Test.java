import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.function.Function;

class Test {
  public final <A> void f1(A transform) {}

  public <B, @ImmutableTypeParameter C> C f2(Function<B, C> fn) {
    return null;
  }

  public final <D, E> void f3(Function<D, E> fn) {
    // BUG: Diagnostic contains: instantiation of 'C' is mutable
    // 'E' is a mutable type variable
    f1(f2(fn));
  }
}
