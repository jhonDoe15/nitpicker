package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
public class Bridges {
    static class G<X> { void g(@CheckForNull X x) {} @Nonnull Object h() { return ""; } }
    @SuppressWarnings("unused")
    static
    class
    GS
        extends G<String> {
        @Override void g(@Nonnull String x) { }
        @Override @Nullable String h() { return null; }
    }
    static abstract class GA extends G<String> {
        @Override abstract void g(@Nonnull String x);
    }
    interface GI<X> { void g(@CheckForNull X x); }
    interface GJ extends GI<String> { @Override void g(@Nonnull String x); }
    void anon() {
        G<String> a = new G<String>() {
            @Override void g(@Nonnull String x) { }
        };
        a.h();
    }
    static class G2<X extends Number> { @Nonnull X h() { return null; } void k(@CheckForNull X x, long l) {} }
    static class GS2 extends G2<Integer> {
        @Override @Nullable Integer h() { return null; }
        @Override void k(@Nonnull Integer x, long l) {}
    }
    static class Co { @Nonnull Object c() { return ""; } }
    static class Co2 extends Co { @Override @CheckForNull String c() { return null; } }
    static class Co3 extends Co {
        @Override @Nonnull String c() { return ""; }
    }
}
