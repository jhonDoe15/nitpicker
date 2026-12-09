import com.google.errorprone.annotations.Immutable;

@Immutable
abstract class B<T extends B<T>> {}
