import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
class ImmutableContainer<T> {}
