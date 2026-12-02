package p;

public class A {
    private volatile Object inst;
    private final Object lock = new Object();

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

    private Object sync;

    synchronized Object whole() {
        if (sync == null) {
            sync = new Object();
        }
        return sync;
    }

    private Object outer;

    Object outerOnly() {
        if (outer == null) {
            synchronized (lock) {
                outer = new Object();
            }
        }
        return outer;
    }

    private Object inner;

    Object innerOnly() {
        synchronized (lock) {
            if (inner == null) {
                inner = new Object();
            }
        }
        return inner;
    }
}
