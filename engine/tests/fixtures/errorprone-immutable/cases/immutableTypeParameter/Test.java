import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;

@Immutable
class Test<@ImmutableTypeParameter T> {
  final T t = null;
}
