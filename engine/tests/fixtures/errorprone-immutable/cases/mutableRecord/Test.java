import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
// BUG: Diagnostic contains: 'R' has field 'xs'
record R(List<String> xs) {}
