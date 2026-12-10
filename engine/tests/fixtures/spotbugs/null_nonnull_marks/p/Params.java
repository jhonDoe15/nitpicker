package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import javax.annotation.meta.When;
public class Params {
    @CheckForNull static Object maybe() { return null; }
    void n1(@Nonnull Object o) {}
    void n2(@edu.umd.cs.findbugs.annotations.NonNull Object o) {}
    void n3(@org.jetbrains.annotations.NotNull Object o) {}
    void n4(@lombok.NonNull Object o) {}
    void n5(@jakarta.annotation.Nonnull Object o) {}
    void n6(@org.springframework.lang.NonNull Object o) {}
    void n7(@androidx.annotation.NonNull Object o) {}
    void n8(@org.jspecify.annotations.NonNull Object o) {}
    void n9(@org.checkerframework.checker.nullness.qual.NonNull Object o) {}
    void n10(@q.MyNonnull Object o) {}
    void n11(@q.MyMaybe Object o) {}
    void n12(@Nonnull(when = When.UNKNOWN) Object o) {}
    void n13(@Nonnull(when = When.ALWAYS) Object o) {}
    void n14(@Nonnull @Nullable Object o) {}
    void n15(@Nullable @Nonnull Object o) {}
    void n16(@CheckForNull @org.jetbrains.annotations.NotNull Object o) {}
    static void s(@Nonnull Object o) {}
    void v(@Nonnull Object... o) {}
    Params() {}
    Params(@Nonnull Object o) {}
    void two(Object a, @Nonnull Object b) {}
    void c1() {
        n1(
            maybe());
    }
    void c2() { n2(maybe()); }
    void c3() { n3(maybe()); }
    void c4() { n4(maybe()); }
    void c5() { n5(maybe()); }
    void c6() { n6(maybe()); }
    void c7() { n7(maybe()); }
    void c8() { n8(maybe()); }
    void c9() { n9(maybe()); }
    void c10() { n10(maybe()); }
    void c11() { n11(maybe()); }
    void c12() { n12(maybe()); }
    void c13() { n13(maybe()); }
    void c14() { n14(maybe()); }
    void c15() { s(maybe()); }
    void c31() { n15(maybe()); }
    void c32() { n16(maybe()); }
    void c16() { v(maybe()); }
    void c17() { new Params(maybe()); }
    void c18() { two(maybe(), maybe()); }
    void c19() { Object o = maybe(); n1(o); }
    void c20() { Object o = maybe(); n1(o); o.hashCode(); }
    void c21(I i) { i.i(maybe()); }
    void c22(Impl i) { i.i(maybe()); }
    void c23() { Object o = maybe(); if (o == null) { System.out.println(); } n1(o); }
    void c24(boolean b) { Object o = b ? "x" : null; n1(o); }
    void c25() { java.util.Objects.requireNonNull(maybe()); }
    void c26() { n1(maybe()); n1(maybe()); }
    void c27() { n1(null); }
    void c28() { Object o = null; n1(o); }
    void c29(@Nullable Object o) { n1(o); if (o == null) { System.out.println(); } }
    void c30() { d1(null); }
    void d1(@Nonnull Object o) { o.hashCode(); }
    interface I { void i(@Nonnull Object o); }
    static class Impl implements I { public void i(Object o) {} }
}
