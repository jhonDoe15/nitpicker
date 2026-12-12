import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;

@Immutable
interface T<@ImmutableTypeParameter T> {}
