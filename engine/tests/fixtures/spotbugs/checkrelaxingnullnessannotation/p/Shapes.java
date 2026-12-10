package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
public class Shapes {
    static class Up {
        void p1(@CheckForNull Object o) {}
        void p2(@CheckForNull Object o) {}
        @Nonnull Object r1() { return ""; }
        @Nonnull Object r2() { return ""; }
    }
    static class Mid extends Up {
        @Override void p1(@Nonnull Object o) {}
        @Override void p2(Object o) {}
        @Override @CheckForNull Object r1() { return null; }
    }
    static class Low extends Mid {
        @Override void p1(@Nonnull Object o) {}
        @Override void p2(@Nonnull Object o) {}
        @Override @CheckForNull Object r1() { return null; }
        @Override @Nullable Object r2() { return null; }
    }
    static class Lower extends Low { @Override void p1(@CheckForNull Object o) {} }
    static class Lowest extends Lower { @Override void p1(@Nonnull Object o) {} }
    static class Ctor { Ctor(@CheckForNull Object o) {} }
    static class Ctor2 extends Ctor { Ctor2(@Nonnull Object o) { super(o); } }
    static class Ctor3 extends Ctor {
        Ctor3(@Nonnull Object o) {
            super(o);
        }
    }
    class Inner { Inner(@CheckForNull Object o) {} }
    class Inner2 extends Inner { Inner2(@Nonnull Object o) { super(o); } }
    static class Priv { private void q(@CheckForNull Object o) {} static void st(@CheckForNull Object o) {} }
    static class Priv2 extends Priv { private void q(@Nonnull Object o) {} static void st(@Nonnull Object o) {} }
    interface D { default void d(@CheckForNull Object o) {} void e(@CheckForNull Object o); }
    interface D2 extends D { @Override default void d(@Nonnull Object o) {} }
    interface F extends D {}
    static abstract class S3 implements F { @Override public void d(@Nonnull Object o) {} }
    static class S implements D { public void e(Object o) {} }
    static class S2 extends S { @Override public void d(@Nonnull Object o) {} @Override public void e(@Nonnull Object o) {} }
    enum E implements D {
        X { @Override public void d(@Nonnull Object o) {} @Override void m(@Nonnull Object o) {} };
        void m(@CheckForNull Object o) {}
        public void e(Object o) {}
    }
    void anon() {
        new Up() { @Override void p2(@Nonnull Object o) {} };
        Runnable r = () -> {};
        r.run();
    }
    static class Two extends Up implements D {
        @Override public void d(@Nonnull Object o) {}
        @Override public void e(@Nonnull Object o) {}
        @Override void p1(@Nonnull Object o) {}
    }
    interface I { void i(@CheckForNull Object o); @Nonnull Object j(); }
    static class Impl implements I { public void i(@Nonnull Object o) {} @Nullable public Object j() { return null; } }
    interface J extends I { @Override void i(@Nonnull Object o); @Override @Nullable Object j(); }
    static abstract class Abs implements I { public abstract void i(@Nonnull Object o); @Nullable public abstract Object j(); }
}
