import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  @SuppressWarnings("Immutable")
  final int[] xs = {1};
}
