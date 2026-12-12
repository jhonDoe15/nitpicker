package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Properties;
import org.jetbrains.annotations.NotNull;
public class Generic {
  static class B1<T> { void a(@CheckForNull T[] t) {} }
  static class S1 extends B1<String> { void a(@Nonnull String[] t) { t.hashCode(); } }
  static class B2<T extends Comparable<T>> { void a(@CheckForNull T t) {} @Nonnull T r() { return null; } }
  static class S2 extends B2<String> { void a(@Nonnull String t) { t.hashCode(); } @CheckForNull String r() { return null; } }
  interface I1<T> { void a(@CheckForNull T t); }
  interface I2<T extends Number> { void a(@CheckForNull T t); }
  static class S3 implements I1<Integer>, I2<Integer> { public void a(@Nonnull Integer t) { t.hashCode(); } }
  interface J extends I1<String> { default void a(@Nonnull String s) { s.hashCode(); } }
  static class B3<T> { void a(@CheckForNull T t, @CheckForNull T u) {} }
  static class S4 extends B3<String> { void a(@Nonnull String t, String u) { t.hashCode(); } }
  static class S5 extends B3<String> { void a(String t, @Nonnull String u) { u.hashCode(); } }
  static class B4<T> { void a(@CheckForNull List<T> t) {} void b(@CheckForNull T... t) {} }
  static class S6 extends B4<String> { void a(@Nonnull List<String> t) { } void b(@Nonnull String... t) { } }
  static abstract class B5<T> { abstract void a(@CheckForNull T t); }
  static abstract class S7<U> extends B5<U> { void a(@Nonnull U t) { } }
  static class S8 extends B5<String> { void a(@Nonnull String t) { t.hashCode(); } }
  static class S9 extends S7<String> { void a(@Nonnull String t) { t.hashCode(); } }
}
