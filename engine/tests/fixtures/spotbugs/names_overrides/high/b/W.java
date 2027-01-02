package high.b;
abstract class Top {
    abstract void absTop(high.a.Thing t);
    private void privTop(Thing t) {
    }
    private void privMis(high.a.Thing t) {
    }
    static void statTop(Thing t) {
    }
    static void statMis(high.a.Thing t) {
    }
    abstract void absExact(Thing t);
    @Deprecated void depTop(high.a.Thing t) {
    }
    void midDep(high.a.Thing t) {
    }
    void two(high.a.Thing t) {
    }
    void two(high.c.Thing t) {
    }
    void owt(high.c.Thing t) {
    }
    void owt(high.a.Thing t) {
    }
    high.a.Thing ret(high.a.Thing t) {
        return t;
    }
    void prims(high.a.Thing t, int i, String s) {
    }
    void mix(high.a.Thing t, java.util.Date d) {
    }
    void part(high.a.Thing t, java.util.Date d) {
    }
    void inner(high.a.Thing.In t) {
    }
    void multi(high.a.Thing[][] t) {
    }
    void thrower(high.a.Thing t) {
        throw new UnsupportedOperationException();
    }
    void vb(high.a.Thing... t) {
    }
    void bothAbs(high.a.Thing t) {
    }
    synchronized void syn(high.a.Thing t) {
    }
}
abstract class Mid extends Top {
    void absTop(high.a.Thing t) {
    }
    void privTop(high.a.Thing t) {
    }
    void privMis(high.a.Thing t) {
    }
    static void statTop(Thing t) {
    }
    static void statMis(high.a.Thing t) {
    }
    void absExact(high.a.Thing t) {
    }
    void depTop(high.a.Thing t) {
    }
    @Deprecated void midDep(high.a.Thing t) {
    }
    abstract void bothAbs(high.a.Thing t);
}
abstract class Low extends Mid {
    void absTop(Thing t) {
    }
    void privTop(Thing t) {
    }
    void privMis(Thing t) {
    }
    static void statTop(Thing t) {
    }
    static void statMis(Thing t) {
    }
    void absExact(Thing t) {
    }
    void depTop(Thing t) {
    }
    void midDep(Thing t) {
    }
    void two(Thing t) {
    }
    void owt(Thing t) {
    }
    high.a.Thing ret(Thing t) {
        return null;
    }
    void prims(Thing t, int i, String s) {
    }
    void mix(Thing t, java.sql.Date d) {
    }
    void part(high.a.Thing t, java.sql.Date d) {
    }
    void inner(Thing.In t) {
    }
    void multi(Thing[][] t) {
    }
    void thrower(Thing t) {
    }
    void vb(Thing... t) {
    }
    void bothAbs(Thing t) {
    }
    void syn(Thing t) {
    }
}
abstract class Gap extends Top {
}
abstract class Gap2 extends Gap {
    void absTop(Thing t) {
    }
    void privMis(Thing t) {
    }
    void depTop(Thing t) {
    }
    void depTop(high.a.Thing t) {
    }
    void two(Thing t) {
    }
    void two(high.a.Thing t) {
    }
    void owt(Thing t) {
    }
    void owt(high.c.Thing t) {
    }
    void prims(Thing t, int i, String s) {
    }
    abstract void prims(high.a.Thing t, int i, String s);
    void mix(Thing t, java.util.Date d) {
    }
    void mix(high.a.Thing t, java.util.Date d) {
    }
}
abstract class Two extends Top {
    void two(Thing t) {
    }
    void two(high.a.Thing t) {
    }
    void two(high.c.Thing t) {
    }
    void owt(Thing t) {
    }
    void owt(high.a.Thing t) {
    }
}
class Set extends java.util.GregorianCalendar {
    public void setTime(java.sql.Date d) {
    }
    public boolean equals(Object o) {
        return true;
    }
    public int compareTo(java.sql.Date d) {
        return 1;
    }
}
class Object {
}
class Eq {
    public boolean equals(Object o) {
        return true;
    }
}
