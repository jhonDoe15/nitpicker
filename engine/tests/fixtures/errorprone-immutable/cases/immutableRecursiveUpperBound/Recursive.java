import com.google.errorprone.annotations.Immutable;

@Immutable
abstract class Recursive<T extends Recursive<T>> {
  final T x = null;
}
