import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"Y"})
// BUG: Diagnostic contains: 'X' is not a container of 'V'
class Test<Y> extends X<Y> {
  private final Y t = null;
}
