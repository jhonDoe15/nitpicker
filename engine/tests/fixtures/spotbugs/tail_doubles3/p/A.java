package p;

public class A {
    private boolean ready;
    private static boolean done;
    private final Object lock = new Object();
    int count;

    void flag() {
        if (!ready) {
            synchronized (lock) {
                if (!ready) {
                    count++;
                    ready = true;
                }
            }
        }
    }

    static void once() {
        if (!done) {
            synchronized (A.class) {
                if (!done) {
                    done = true;
                }
            }
        }
    }

    private boolean seen;

    void early() {
        if (seen) {
            return;
        }
        synchronized (lock) {
            if (!seen) {
                count++;
                seen = true;
            }
        }
    }
}
