package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import javax.annotation.meta.When;
public class Returns {
    @CheckForNull static Object maybe() { return null; }
    @Nonnull Object r1() {
        return maybe();
    }
    @Nonnull Object r2() { Object o = maybe(); return o; }
    @org.jetbrains.annotations.NotNull Object r3() { return maybe(); }
    @Nonnull Object r4(boolean b) { if (b) { return maybe(); } return ""; }
    @Nonnull static Object r5() { return maybe(); }
    @Nonnull(when = When.MAYBE) Object r6() { return maybe(); }
    @org.jspecify.annotations.NonNull Object r7() { return maybe(); }
    @q.MyNonnull Object r8() { return maybe(); }
    @androidx.annotation.NonNull Object r9() { return maybe(); }
    @org.springframework.lang.NonNull Object r10() { return maybe(); }
    @jakarta.annotation.Nonnull Object r11() { return maybe(); }
    @Nonnull Object r12() { return null; }
    @Nonnull Object r13(boolean b) { return b ? "x" : null; }
    @Nonnull Object r14() {
        java.util.function.Supplier<Object> s = () -> maybe();
        I i = () -> maybe();
        return s;
    }
    @Nonnull Object r15() {
        return new Object() {
            Object get() { return maybe(); }
        };
    }
    static class Sub extends Returns { @Override Object r1() { return maybe(); } }
    interface I { @Nonnull Object i(); }
    static class Impl implements I { public Object i() { return maybe(); } }
    @Nonnull Object k1() { return ""; }
    Object k2() { return ""; }
    @Nonnull Object k3(boolean b) { return b ? "" : null; }
    void k4() { if (k1() == null) { System.out.println(); } }
    void k5() { if (k2() == null) { System.out.println(); } }
    void k6() { if (k3(true) == null) { System.out.println(); } }
    void k7() { Object o = r1(); if (o == null) { System.out.println(); } }
    void k8() { if ("x".trim() == null) { System.out.println(); } }
    void k9() { if (String.valueOf(1) == null) { System.out.println(); } }
    void k10() { if (new StringBuilder().append("a") == null) { System.out.println(); } }
    void k11() { if (Sub.class.getName() == null) { System.out.println(); } }
    void k12(Impl i) { if (i.i() == null) { System.out.println(); } }
    @Nullable Object k13() { return ""; }
    void k14() { if (k13() == null) { System.out.println(); } }
}
