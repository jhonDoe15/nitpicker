import com.google.errorprone.annotations.Immutable;

@Immutable
class A implements B<A> {
  final B<A> value = null;
}
