import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class Test<T extends ImmutableList<String>> {
  final T t = null;
}
