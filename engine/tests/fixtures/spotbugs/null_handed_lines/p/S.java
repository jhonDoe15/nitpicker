package p;

public class S {
    public S(Object o) {
        o.hashCode();
    }

    public S(Object o, Object x) {
        o.hashCode();
    }

    static Object a() {
        return "a";
    }

    static void foo(Object o) {
    }
}
