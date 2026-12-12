package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import javax.annotation.meta.When;
public class Params {
    public static class Up {
        protected void b(@CheckForNull Object o) {}
        void b2(@CheckForNull Object o) {}
        void b3(@CheckForNull Object o) {}
        void b4(@CheckForNull Object o) {}
        void b5(@CheckForNull Object o) {}
        void b6(@q.Nick Object o) {}
        void b7(@edu.umd.cs.findbugs.annotations.Nullable Object o) {}
        void b8(@edu.umd.cs.findbugs.annotations.CheckForNull Object o) {}
        void b9(Object a, @CheckForNull Object second, @CheckForNull Object third) {}
        void b10(@CheckForNull Object o) {}
        void b11(@CheckForNull Object o) {}
        void b12(@CheckForNull Object o) {}
        void b13(@Nonnull(when = When.MAYBE) Object o) {}
        void b14(@CheckForNull Object o) {}
        void b15(@CheckForNull Object o) {}
        void b16(@CheckForNull Object o) {}
        void b17(@CheckForNull Object o) {}
        void b18(@CheckForNull Object o) {}
        void b19(@CheckForNull Object o) {}
        void b20(@CheckForNull Object o) {}
        void b21(@CheckForNull Object o) {}
        void b22(@CheckForNull Object o) {}
        void b23(@CheckForNull Object o) {}
        void b24(@CheckForNull Object o) {}
        void b25(@CheckForNull Object o) {}
        void b26(@CheckForNull Object o) {}
        void b27(@CheckForNull Object o) {}
        void s1(@q.CheckForNull Object o) {}
        void s2(@jakarta.annotation.Nullable Object o) {}
        void s3(@org.jspecify.annotations.Nullable Object o) {}
        void s4(@androidx.annotation.Nullable Object o) {}
        void s5(@org.checkerframework.checker.nullness.qual.Nullable Object o) {}
        void s6(@org.springframework.lang.Nullable Object o) {}
        void s7(@org.jetbrains.annotations.Nullable Object o) {}
        void s8(@q.Nullable Object o) {}
        void s9(@Nullable Object o) {}
        void z(@CheckForNull String x) {}
        void y(@CheckForNull Object x) {}
        void o(@CheckForNull Object x) {}
        void w(@CheckForNull Object x) {}
        void lg(long a, @CheckForNull Object x) {}
        void lg2(long a, Object b, @CheckForNull Object c) {}
        void v(@CheckForNull Object... x) {}
        void pk(@CheckForNull Object o) {}
    }
    static class Down extends Up {
        @Override
        protected void b(@Nonnull Object o) {
            System.out.println(o);
        }
        @Override void b2(@edu.umd.cs.findbugs.annotations.NonNull Object o) {}
        @Override void b3(@org.jetbrains.annotations.NotNull Object o) {}
        @Override void b4(@lombok.NonNull Object o) {}
        @Override void b5(@q.NonNull Object o) {}
        @Override void b6(@Nonnull Object o) {}
        @Override void b7(@Nonnull Object o) {}
        @Override void b8(@Nonnull Object o) {}
        @Override void b9(@Nonnull Object a, @Nonnull Object second, @Nonnull Object third) {}
        @Override void b10(@CheckForNull Object o) {}
        @Override void b11(@Nullable Object o) {}
        @Override void b12(Object o) {}
        @Override void b13(@Nonnull Object o) {}
        @Override void b14(@q.Nonnull Object o) {}
        @Override void b15(@q.NotNull Object o) {}
        @Override void b16(@jakarta.annotation.Nonnull Object o) {}
        @Override void b17(@org.jspecify.annotations.NonNull Object o) {}
        @Override void b18(@androidx.annotation.NonNull Object o) {}
        @Override void b19(@org.springframework.lang.NonNull Object o) {}
        @Override void b20(@q.Nullable Object o) {}
        @Override void b21(@org.jetbrains.annotations.Nullable Object o) {}
        @Override void b22(@Nonnull(when = When.UNKNOWN) Object o) {}
        @Override void b23(@edu.umd.cs.findbugs.annotations.UnknownNullness Object o) {}
        @Override void b24(@Nonnull @Nullable Object o) {}
        @Override void b25(@Nullable @Nonnull Object o) {}
        @Override void b26(@q.TypeNonNull Object o) {}
        @Override
        void b27(@Nonnull Object o) {

        }
        @Override void s1(@Nonnull Object o) {}
        @Override void s2(@Nonnull Object o) {}
        @Override void s3(@Nonnull Object o) {}
        @Override void s4(@Nonnull Object o) {}
        @Override void s5(@Nonnull Object o) {}
        @Override void s6(@Nonnull Object o) {}
        @Override void s7(@Nonnull Object o) {}
        @Override void s8(@Nonnull Object o) {}
        @Override void s9(@Nonnull Object o) {}
        void z(@Nonnull Integer x) {}
        void y(@Nonnull int x) {}
        void o(@Nonnull String x) {}
        void w(@Nonnull Object x, Object y) {}
        @Override void lg(long a, @Nonnull Object x) {}
        @Override void lg2(long a, Object b, @Nonnull Object c) {}
        @Override void v(@Nonnull Object... x) {}
    }
    @javax.annotation.ParametersAreNonnullByDefault
    static class Def extends Up {
        @Override protected void b(Object o) {}
    }
}
