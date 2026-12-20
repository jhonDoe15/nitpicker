class Waits {
    final Object lock = new Object();
    boolean ready;

    void plain() throws InterruptedException {
        synchronized (lock) {
            lock.wait();
            lock.wait();
        }
    }

    void outside() throws InterruptedException {
        if (ready) synchronized (lock) {
            ready = false;
            lock.wait();
        }
    }

    void guarded() throws InterruptedException {
        synchronized (lock) {
            if (ready) lock.wait();
        }
        synchronized (lock) {
            while (!ready) lock.wait();
        }
    }

    void reset() throws InterruptedException {
        synchronized (lock) {
            if (ready) return;
            lock.wait();
        }
        synchronized (lock) {
            do { lock.wait(); } while (!ready);
        }
    }

    synchronized void method() throws InterruptedException {
        wait();
    }

    void timed() throws InterruptedException {
        synchronized (lock) {
            if (false) lock.wait();
            lock.wait(10);
            lock.wait();
        }
    }
}
