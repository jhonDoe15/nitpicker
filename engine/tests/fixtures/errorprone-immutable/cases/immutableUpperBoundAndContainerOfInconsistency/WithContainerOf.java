import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class WithContainerOf<T extends ImmutableInterface> {
  final T x = null;
}
