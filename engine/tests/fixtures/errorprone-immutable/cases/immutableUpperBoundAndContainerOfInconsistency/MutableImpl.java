import com.google.errorprone.annotations.Immutable;

@SuppressWarnings("Immutable")
class MutableImpl implements ImmutableInterface {
  int mutableField;
}
