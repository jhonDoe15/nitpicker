import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable
class Test<T extends MyImmutableType, U extends T> {
  final T t = null;
  final U u = null;
  final ImmutableList<? extends U> v = null;
}
