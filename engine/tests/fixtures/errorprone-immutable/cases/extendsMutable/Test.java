import com.google.errorprone.annotations.Immutable;

@Immutable
// BUG: Diagnostic contains: 'Super' has non-final field 'x'
class Test extends Super {}
