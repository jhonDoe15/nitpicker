package p;

public class A {
    private Object inst;
    private final Object lock = new Object();

    Object inverted() {
        if (inst != null) {
            return inst;
        } else {
            synchronized (lock) {
                if (inst == null) {
                    inst = new Object();
                }
                return inst;
            }
        }
    }

    Object bothNotNull() {
        if (inst != null) {
            synchronized (lock) {
                if (inst != null) {
                    inst = null;
                }
            }
        }
        return inst;
    }

    private Object cached;

    Object early() {
        if (cached != null) {
            return cached;
        }
        synchronized (lock) {
            if (cached == null) {
                cached = new Object();
            }
            return cached;
        }
    }

    private Object busy;

    Object busyThen() {
        if (busy != null) {
            count++;
            count++;
            count++;
            return busy;
        } else {
            synchronized (lock) {
                if (busy == null) {
                    busy = new Object();
                }
            }
        }
        return busy;
    }

    int count;
}
