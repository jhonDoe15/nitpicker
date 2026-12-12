import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  final WithContainerOf<ImmutableInterface> a = null;
  final WithoutContainerOf<ImmutableInterface> b = null;
  // MutableImpl is assumed to be immutable given it subclasses ImmutableInterface.
  final WithContainerOf<MutableImpl> c = null;
  final WithoutContainerOf<MutableImpl> d = null;
}
