import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;

@Immutable
// BUG: Diagnostic contains: 'S' required instantiation of 'X' with type parameters, but was raw
class T<@ImmutableTypeParameter X> extends S {}
