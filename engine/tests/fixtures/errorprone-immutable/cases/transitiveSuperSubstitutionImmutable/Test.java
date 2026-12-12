import com.google.errorprone.annotations.Immutable;

@Immutable
class Test extends MiddleClass<String> {
  final MiddleClass<String> f = null;
}
