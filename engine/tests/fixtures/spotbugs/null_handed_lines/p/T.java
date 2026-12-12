package p;

public class T {
    Object f;

    Object c1(Object o) {
        if (o == null) {
            f = o;
        }
        Object x = new S(o,
                S.a());
        return x;
    }

    Object c2(Object o) {
        if (o == null) {
            f = o;
        }
        Object x;
        x = new S(o, S.a()
                .toString());
        return x;
    }

    void c3(Object o) {
        if (o == null) {
            f = o;
        }
        S.foo(
                new S(o));
    }

    Object c4(Object o) {
        if (o == null) {
            f = o;
        }
        Object x =
                new S(o);
        return x;
    }

    Object c5(Object o) {
        if (o == null) {
            f = o;
        }
        return
                new S(o);
    }

    Object c6(Object o) {
        if (o == null) {
            f = o;
        }
        Object x = new S(
                o);
        return x;
    }

    Object c7(Object o) {
        if (o == null) {
            f = o;
        }
        Object x = new S(S.a(),
                o);
        return x;
    }

    Object c8(Object o) {
        if (o == null) {
            f = o;
        }
        Object x = new S(o, (Object) new S(
                "z"));
        return x;
    }

    Object c9(Object o) {
        if (o == null) {
            f = o;
        }
        Object x = new S(o, o == null
                ? "a" : "b");
        return x;
    }
}
