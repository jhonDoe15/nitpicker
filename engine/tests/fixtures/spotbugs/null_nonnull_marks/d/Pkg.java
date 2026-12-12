package d;
public class Pkg {
    @javax.annotation.CheckForNull public static Object maybe() { return null; }
    public static void take(Object o) {}
    void c1() { take(maybe()); }
    Object c2() { return maybe(); }
}
