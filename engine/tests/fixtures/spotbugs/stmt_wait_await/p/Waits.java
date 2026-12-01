package p;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.Lock;

public class Waits {
    private final Condition ready;
    private final Lock lock;
    private final CountDownLatch latch = new CountDownLatch(1);
    private final Object monitor = new Object();

    Waits(Condition ready, Lock lock) {
        this.ready = ready;
        this.lock = lock;
    }

    void onCondition() throws InterruptedException {
        ready.wait();
    }

    void onConditionTimed() throws InterruptedException {
        ready.wait(100L);
    }

    void onConditionNotify() {
        ready.notify();
    }

    void onConditionNotifyAll() {
        ready.notifyAll();
    }

    void onLock() throws InterruptedException {
        lock.wait();
    }

    void onLockTimed() throws InterruptedException {
        lock.wait(100L);
    }

    void onLockNotify() {
        lock.notify();
    }

    void onLockNotifyAll() {
        lock.notifyAll();
    }

    void onLatch() throws InterruptedException {
        latch.wait();
    }

    void onLatchTimed() throws InterruptedException {
        latch.wait(100L);
    }

    void onLatchNotify() {
        latch.notify();
    }

    void onLatchNotifyAll() {
        latch.notifyAll();
    }

    void plain() throws InterruptedException {
        synchronized (monitor) {
            monitor.wait();
            monitor.wait(10L);
            monitor.notify();
            monitor.notifyAll();
        }
    }

    void own() throws InterruptedException {
        synchronized (this) {
            wait();
            notifyAll();
        }
    }
}
