import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
// BUG: Diagnostic contains: instantiated with mutable type for 'M'
class Test extends MiddleClass<List> {}
