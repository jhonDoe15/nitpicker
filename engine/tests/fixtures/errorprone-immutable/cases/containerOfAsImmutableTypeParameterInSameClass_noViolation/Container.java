import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"T"})
class Container<T> {
  GenericWithImmutableParam<T> method() {
    return null;
  }
}
