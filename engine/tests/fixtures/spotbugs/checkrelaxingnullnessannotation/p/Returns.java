package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import javax.annotation.meta.When;
public class Returns {
    public static class Up {
        @Nonnull Object r1() { return ""; }
        @edu.umd.cs.findbugs.annotations.NonNull Object r2() { return ""; }
        @org.jetbrains.annotations.NotNull Object r3() { return ""; }
        @lombok.NonNull Object r4() { return ""; }
        @Nonnull Object r5() { return ""; }
        @Nonnull Object r6() { return ""; }
        @Nonnull Object r7() { return ""; }
        @Nonnull Object r8() { return ""; }
        @Nonnull Object r9() { return ""; }
        @Nonnull Object r10() { return ""; }
        @Nonnull Object r11() { return ""; }
        @Nonnull Object r12() { return ""; }
        @q.NonNull Object r13() { return ""; }
        @CheckForNull Object r14() { return ""; }
        @Nonnull static Object s1() { return ""; }
        @Nullable Object r15() { return ""; }
        @Nonnull Object r16() { return ""; }
        @Nonnull Object r17() { return ""; }
        @Nonnull Object r18() { return ""; }
        @Nonnull Object r19() { return ""; }
        @Nonnull Object r20(@CheckForNull Object x) { return ""; }
        @q.Nonnull Object t1() { return ""; }
        @q.NotNull Object t2() { return ""; }
        @jakarta.annotation.Nonnull Object t3() { return ""; }
        @org.jspecify.annotations.NonNull Object t4() { return ""; }
        @androidx.annotation.NonNull Object t5() { return ""; }
        @org.checkerframework.checker.nullness.qual.NonNull Object t6() { return ""; }
        @org.springframework.lang.NonNull Object t7() { return ""; }
        Object t8() { return ""; }
    }
    static class Down extends Up {
        @Override @Nullable Object r1() { return null; }
        @Override @Nullable Object r2() { return null; }
        @Override @Nullable Object r3() { return null; }
        @Override @Nullable Object r4() { return null; }
        @Override @edu.umd.cs.findbugs.annotations.Nullable Object r5() { return null; }
        @Override @q.Nick Object r6() { return null; }
        @Override @org.jetbrains.annotations.Nullable Object r7() { return null; }
        @Override @edu.umd.cs.findbugs.annotations.CheckForNull Object r8() { return null; }
        @Override @Nonnull(when = When.MAYBE) Object r9() { return null; }
        @Override @edu.umd.cs.findbugs.annotations.UnknownNullness Object r10() { return null; }
        @Override @Nonnull Object r11() { return ""; }
        @Override
        @Nullable
        Object r12() {
            String s = "x";
            return s.isEmpty() ? null : s;
        }
        @Override @Nullable Object r13() { return null; }
        @Override @Nullable Object r14() { return null; }
        @Nullable static Object s1() { return null; }
        @Override @CheckForNull Object r15() { return null; }
        @Override Object r16() { return null; }
        @Override @jakarta.annotation.Nullable Object r17() { return null; }
        @Override @org.jspecify.annotations.Nullable Object r18() { return null; }
        @Override @CheckForNull Object r19() {
            return null; }
        @Override @Nullable Object r20(@Nonnull Object x) { return null; }
        @Override @Nullable Object t1() { return null; }
        @Override @Nullable Object t2() { return null; }
        @Override @Nullable Object t3() { return null; }
        @Override @Nullable Object t4() { return null; }
        @Override @Nullable Object t5() { return null; }
        @Override @Nullable Object t6() { return null; }
        @Override @Nullable Object t7() { return null; }
        @Override @CheckForNull Object t8() { return null; }
    }
    @edu.umd.cs.findbugs.annotations.ReturnValuesAreNonnullByDefault
    static class RUp { Object r() { return ""; } }
    static class RDown extends RUp { @Override @Nullable Object r() { return null; } }
}
