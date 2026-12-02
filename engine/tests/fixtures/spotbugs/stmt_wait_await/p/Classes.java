package p;

import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Semaphore;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;

public class Classes {
    private final ReentrantLock reentrant = new ReentrantLock();
    private final Semaphore semaphore = new Semaphore(1);
    private final ConcurrentHashMap<String, String> map = new ConcurrentHashMap<>();
    private final Condition made = new ReentrantLock().newCondition();
    private final Object any = new Object();

    void reentrantWait() throws InterruptedException {
        reentrant.wait();
    }

    void reentrantNotify() {
        reentrant.notify();
    }

    void semaphoreWait() throws InterruptedException {
        semaphore.wait(5L);
    }

    void semaphoreNotifyAll() {
        semaphore.notifyAll();
    }

    void mapWait() throws InterruptedException {
        map.wait();
    }

    void mapNotify() {
        map.notify();
    }

    void localLatch() throws InterruptedException {
        java.util.concurrent.CountDownLatch local = new java.util.concurrent.CountDownLatch(1);
        local.wait();
    }

    void viaObject(Object value) throws InterruptedException {
        value.wait();
    }

    void conditionOwn() throws InterruptedException {
        made.wait();
    }

    void loop() throws InterruptedException {
        while (map.isEmpty()) {
            semaphore.wait();
        }
    }

    void timedNanos() throws InterruptedException {
        semaphore.wait(5L, 6);
    }
}
