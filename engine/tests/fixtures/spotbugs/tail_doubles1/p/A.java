package p;

public class A {
    private static Object shared;
    private Object inst;
    private final Object lock = new Object();

    static Object statics() {
        if (shared == null) {
            synchronized (A.class) {
                if (shared == null) {
                    shared = new Object();
                }
            }
        }
        return shared;
    }

    Object instance() {
        if (inst == null) {
            synchronized (lock) {
                if (inst == null) {
                    inst = new Object();
                }
            }
        }
        return inst;
    }
}
