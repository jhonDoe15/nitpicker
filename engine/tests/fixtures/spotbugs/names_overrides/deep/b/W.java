package deep.b;
class M extends deep.a.Base {
    public void one(Thing t) {
    }
    public void dep(Thing t) {
    }
    public void three(deep.a.Thing t) {
    }
    public void four(deep.a.Thing t) {
    }
    public void five(Thing t, long i) {
    }
    private void sev(Thing t) {
    }
    public void nine(deep.a.Thing t) {
    }
    public void ten(Thing t) {
    }
    public void el(deep.a.Thing t, deep.a.Thing u) {
    }
    public void tw(Thing t) {
    }
    private void thi(Thing t) {
    }
    static void fo(Thing t) {
    }
    abstract static class AA extends deep.a.Base {
        abstract void fi(Thing t);
    }
}
class N extends M {
    public void one(deep.a.Thing t) {
    }
    public void two(deep.a.Thing t) {
    }
    public void three(Thing t) {
    }
    public void four(Thing t) {
    }
    public void five(deep.a.Thing t, long i) {
    }
    public void sev(deep.a.Thing t) {
    }
    public void nine(deep.a.Thing t) {
    }
    public void nine(Thing t) {
    }
    public void thi(deep.a.Thing t) {
    }
    public void fo(deep.a.Thing t) {
    }
}
class O extends N {
    public void one(Thing t) {
    }
    public void two(Thing t) {
    }
    public void three(deep.a.Thing t) {
    }
    public void four(deep.a.Thing t) {
    }
    public void six(Thing t) {
    }
    public void thi(Thing t) {
    }
}
class S {
    public void six(deep.a.Thing t) {
    }
}
class S1 extends S {
    public void six(Thing t) {
    }
}
class S2 extends S1 {
    public void six(deep.a.Thing t) {
    }
}
class S3 extends S2 {
    public void six(Thing t) {
    }
}
@Deprecated class X extends deep.a.Base {
    public void one(Thing t) {
    }
    static class Y extends deep.a.Base {
        public void one(Thing t) {
        }
    }
}
class Z extends deep.a.Base {
    Object o = new deep.a.Base() {
        public void one(Thing t) {
        }
    };
    class one {
    }
    void lon(java.sql.Date d) {
    }
}
enum G {
    P {
        void go(deep.a.Thing t) {
        }
    };
    void go(Thing t) {
    }
}
