package s;
import org.springframework.lang.Nullable;
public class Spring {
    @javax.annotation.CheckForNull public static Object maybe() { return null; }
    public void t(Object o) {}
    public void n(@Nullable Object o) {}
    public static Object give() { return maybe(); }
    @Nullable public Object loose() { return maybe(); }
    void c1() { t(maybe()); }
    void c2() { n(maybe()); }
    void c3() { if (give() == null) { System.out.println(); } }
    void c4() { if (loose() == null) { System.out.println(); } }
    void c5() { d.Pkg.take(maybe()); }
}
