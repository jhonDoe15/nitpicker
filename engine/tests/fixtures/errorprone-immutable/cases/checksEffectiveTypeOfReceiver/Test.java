import com.google.errorprone.annotations.Immutable;
import java.util.function.Function;

@Immutable
abstract class Test {
  @Immutable
  interface ImmutableFunction<A, B> extends Function<A, B> {
    default <C> ImmutableFunction<A, C> andThen(ImmutableFunction<B, C> fn) {
      return x -> fn.apply(apply(x));
    }
  }
}
