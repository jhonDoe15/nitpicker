package p;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CyclicBarrier;
import java.util.concurrent.Exchanger;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Phaser;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.locks.Condition;

public class More {
    private final CyclicBarrier barrier = new CyclicBarrier(2);
    private final Phaser phaser = new Phaser();
    private final Exchanger<String> exchanger = new Exchanger<>();
    private final CompletableFuture<String> future = new CompletableFuture<>();
    private ExecutorService pool;
    private Mine mine;
    private Own own;

    static class Mine implements Condition {
        public void await() {}
        public void awaitUninterruptibly() {}
        public long awaitNanos(long n) { return n; }
        public boolean await(long t, java.util.concurrent.TimeUnit u) { return true; }
        public boolean awaitUntil(java.util.Date d) { return true; }
        public void signal() {}
        public void signalAll() {}
    }

    static class Own extends CountDownLatch {
        Own() {
            super(1);
        }
    }

    void barrierWait() throws InterruptedException {
        barrier.wait();
    }

    void barrierNotify() {
        barrier.notify();
    }

    void phaserWait() throws InterruptedException {
        phaser.wait();
    }

    void exchangerWait() throws InterruptedException {
        exchanger.wait();
    }

    void futureWait() throws InterruptedException {
        future.wait();
    }

    void poolWait() throws InterruptedException {
        pool.wait();
    }

    void mineWait() throws InterruptedException {
        mine.wait();
    }

    void ownWait() throws InterruptedException {
        own.wait();
    }

    void ownNotify() {
        own.notify();
    }
}
