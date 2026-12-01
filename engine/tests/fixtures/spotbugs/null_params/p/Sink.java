package p;
public class Sink {
    public Sink() { }
    public Sink(Object o) { o.hashCode(); }
    public Sink(Object o, int k) { this(o); }
    public Sink(int k, Object o) { this(null); }
    public static void st(Object o) { o.hashCode(); }
    private void pv(Object o) { o.hashCode(); }
    public final void fin(Object o) { o.hashCode(); }
    public void free(Object o) { o.hashCode(); }
    public void over(Object o) { o.hashCode(); }
    public void twice(Object a, Object b) { a.hashCode(); b.hashCode(); }
    public static void va(Object... xs) { xs.hashCode(); }
    public static void keep(Object o) { o.hashCode(); }
    public void callPrivate(boolean c) { Object o = null; pv(o); }
    @Nullable public Object nul() { return null; }
}
