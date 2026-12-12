import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"Y"})
// BUG: Diagnostic contains: 'X' is not a container of 'V'
class Test<Y> implements X<Y> {
  private final Y t = null;
}
