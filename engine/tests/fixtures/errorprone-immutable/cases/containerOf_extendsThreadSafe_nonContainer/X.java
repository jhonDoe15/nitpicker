import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"V"})
class X<U, V> {}
