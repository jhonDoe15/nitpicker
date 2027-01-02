package base.b;
abstract class Q1 extends base.a.Base implements base.a.Face {
    public void plain(Thing t) {
    }
    public void both(Thing t, int i) {
    }
    public void dated(java.sql.Date d) {
    }
    public static void stat(Thing t) {
    }
    void pack(Thing t) {
    }
    protected void prot(Thing t) {
    }
    private void priv(Thing t) {
    }
    public void fin(Thing t) {
    }
    public void array(Thing[] t) {
    }
    public void pair(Thing t, Thing u) {
    }
    public int ret(Thing t) {
        return 1;
    }
    public void abs(Thing t) {
    }
    public void over(Thing t) {
    }
    public Thing self(Thing t) {
        return t;
    }
    public void named(Thing.In t) {
    }
    public <X extends Thing> void gen(X x) {
    }
    public void rooted(Thing t) {
    }
    public void faced(Thing t) {
    }
    public void defaulted(Thing t) {
    }
}
abstract class Q2 extends base.a.Base {
    public void pair(Thing t, base.a.Thing u) {
    }
    protected void plain(Thing t) {
    }
    public long ret(Thing t) {
        return 1;
    }
    public void prot(Thing t) {
    }
    public void dated(java.sql.Date d, int i) {
    }
    public static void both(Thing t, int i) {
    }
    public void stat(Thing t) {
    }
    public base.a.Thing self(Thing t) {
        return t == null ? null : null;
    }
}
abstract class Q3 extends base.a.Base {
    public void plain(Thing t) {
    }
    public void plain(base.a.Thing t) {
    }
    private void both(Thing t, int i) {
    }
    @Deprecated public void prot(Thing t) {
    }
    public abstract void array(Thing[] t);
    public void rooted(base.a.Thing t) {
    }
}
abstract class Q4 extends Q3 {
    public void both(Thing t, int i) {
    }
    public void prot(Thing t) {
    }
    public void rooted(Thing t) {
    }
    public void plain(Thing t) {
    }
}
abstract class Q5 extends Q1 {
    public void over(base.a.Thing t) {
    }
    public void both(base.a.Thing t, int i) {
    }
}
abstract class Q6 implements base.a.Face {
    public void faced(Thing t) {
    }
}
