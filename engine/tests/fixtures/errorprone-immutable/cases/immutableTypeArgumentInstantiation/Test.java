import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  final Holder<String> h = null;
}
