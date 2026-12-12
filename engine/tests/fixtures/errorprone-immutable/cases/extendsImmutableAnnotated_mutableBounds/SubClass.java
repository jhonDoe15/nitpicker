import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
// BUG: Diagnostic contains: instantiated with mutable type for 'A'
public class SubClass extends SuperMost<List<String>> {}
