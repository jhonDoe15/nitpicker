import com.google.errorprone.annotations.Immutable;

@Immutable
interface B<T extends B<T>> {}
