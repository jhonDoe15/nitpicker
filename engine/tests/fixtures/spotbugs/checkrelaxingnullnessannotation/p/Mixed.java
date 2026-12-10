package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Properties;
import org.jetbrains.annotations.NotNull;
public class Mixed {
  static class B0 { void m(@CheckForNull Object o) {} @Nonnull Object r() { return ""; } void k(@Nonnull Object o) {} @CheckForNull Object s() { return null; } }
  static class C1 extends B0 { @Nonnull @CheckForNull Object r() { return null; } }
  static class C2 extends B0 { @CheckForNull @Nonnull Object r() { return null; } }
  static class C3 extends B0 { void m(@Nonnull @CheckForNull Object o) { } }
  static class C4 extends B0 { void m(@CheckForNull @Nonnull Object o) { o.hashCode(); } }
  static class C5 extends B0 { @Nonnull @Nullable Object r() { return null; } void m(@Nonnull @Nullable Object o) { } }
  static class C6 extends B0 { @Nullable @Nonnull Object r() { return null; } void m(@Nullable @Nonnull Object o) { } }
  static class C7 extends B0 { void k(@CheckForNull @Nonnull Object o) { } }
  static class C8 extends B0 { @Nonnull @CheckForNull Object s() { return null; } }
  static class C9 extends B0 { void m(@Nonnull @javax.annotation.CheckForNull Object o) { } }
  static class B { void m(@CheckForNull Object o) {} void n(@org.jetbrains.annotations.Nullable Object o) {} @Nonnull Object r() { return ""; } @NotNull Object q() { return ""; } }
  static class D1 extends B { void m(@Nonnull @Nullable @CheckForNull Object o) {} }
  static class D2 extends B { void m(@CheckForNull @Nullable @Nonnull Object o) {} }
  static class D3 extends B { void m(@Nullable @Nonnull @CheckForNull Object o) {} }
  static class D4 extends B { void n(@Nonnull @org.jetbrains.annotations.Nullable Object o) {} }
  static class D5 extends B { void n(@org.jetbrains.annotations.Nullable @Nonnull Object o) {} }
  static class D6 extends B { void n(@NotNull @CheckForNull Object o) {} void m(@NotNull @CheckForNull Object o) {} }
  static class D7 extends B { void m(@CheckForNull @NotNull Object o) {} @CheckForNull @NotNull Object r() { return null; } @NotNull @CheckForNull Object q() { return null; } }
  static class D8 extends B { @Nonnull @CheckForNull Object q() { return null; } @Nullable @Nonnull Object r() { return null; } }
}
