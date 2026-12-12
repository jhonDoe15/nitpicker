import com.google.errorprone.annotations.Immutable;

@Immutable
class WithoutContainerOf<T extends ImmutableInterface> {
  final T x = null;
}
