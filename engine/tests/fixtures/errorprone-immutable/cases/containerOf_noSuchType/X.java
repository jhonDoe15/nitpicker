import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "Z")
// BUG: Diagnostic contains: could not find type(s) referenced by containerOf: Z
public class X<T> {
  final int xs = 1;
}
