import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"Y"})
class Test<Y> extends X<Object, Y> {
  private final Y t = null;
}
