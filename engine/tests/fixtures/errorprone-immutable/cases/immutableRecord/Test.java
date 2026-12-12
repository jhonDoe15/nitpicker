import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable
record R(ImmutableList<String> xs) {}
