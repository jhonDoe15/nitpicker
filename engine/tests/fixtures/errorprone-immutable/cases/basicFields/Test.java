import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  final int a = 42;
  final String b = null;
  final java.lang.String c = null;
  final com.google.common.collect.ImmutableList<String> d = null;
  final ImmutableList<Integer> e = null;
  final Deprecated dep = null;
  final Class<?> clazz = Class.class;
}
