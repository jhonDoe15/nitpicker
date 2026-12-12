import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  final ImmutableList<ImmutableList<ImmutableList<String>>> l = null;
}
