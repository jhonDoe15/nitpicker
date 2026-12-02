package p;

public class A {
    boolean tern(Object a, Object b) {
        return a != null
            ? a == b
            : b == a;
    }
}
