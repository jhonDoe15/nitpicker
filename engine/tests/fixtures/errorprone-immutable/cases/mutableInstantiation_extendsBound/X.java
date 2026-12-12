import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
public class X<T> {
  final ImmutableList<? extends T> xs = null;
}
