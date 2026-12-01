package p;

public class A {
    private Object inst;
    private final Object lock = new Object();

    Object copied() {
        Object local = inst;
        if (local == null) {
            synchronized (lock) {
                local = inst;
                if (local == null) {
                    inst = local = new Object();
                }
            }
        }
        return local;
    }

    Object copiedOnce() {
        Object local = inst;
        if (local == null) {
            synchronized (lock) {
                if (inst == null) {
                    inst = new Object();
                }
            }
        }
        return inst;
    }
}
