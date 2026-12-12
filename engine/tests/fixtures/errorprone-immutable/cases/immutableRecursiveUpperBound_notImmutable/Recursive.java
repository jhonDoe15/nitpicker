import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
abstract class Recursive<T extends Recursive<T>> {
  final T x = null;
  // BUG: Diagnostic contains: 'Recursive' has field 'y' of type 'java.util.List<T>'
  final List<T> y = null;
}
