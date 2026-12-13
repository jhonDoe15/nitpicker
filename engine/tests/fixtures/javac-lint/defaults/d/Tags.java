package d;
/** @deprecated */
public
class Tags {
    /** @deprecated */
    @SuppressWarnings("x")
    public
    int a, b;
    /**
     * @deprecated
     */
    public
    void
    m() {}
    /** @deprecated */ Tags() {}
    /** @deprecated */ enum En { /** @deprecated */ A, B }
    /** @deprecated */ interface I { /** @deprecated */ int X = 1; }
    /** @deprecated */ @interface An { /** @deprecated */ int v(); }
    /** @deprecated */ record R(int x) {}
    /** @deprecated */ @Deprecated void ok() {}
    /** not deprecated @deprecated */ void inline() {}
    /** {@deprecated} */ void braces() {}
    /*  @deprecated */ void plain() {}
    /** @deprecated */ /* c */ void after() {}
    /** @deprecated */ void second() {}  /** @deprecated */ void third() {}
    void local() { /** @deprecated */ class L {} /** @deprecated */ int z = 0; }
    public
    strictfp
    double s() { return 0; }
    strictfp class SC {}
    strictfp interface SI {}
    void sync(Integer i, Object o, java.time.LocalDate d, Runnable r) {
        synchronized (i) {} synchronized (o) {} synchronized (d) {}
        synchronized (Integer.valueOf(1)) {}
        synchronized (
           i) {}
    }
}
