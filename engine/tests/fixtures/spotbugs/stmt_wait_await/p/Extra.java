package p;

import java.util.concurrent.CountDownLatch;

public class Extra {
    private static final CountDownLatch SHARED = new CountDownLatch(1);
    private final CountDownLatch latch = new CountDownLatch(1);

    CountDownLatch get() {
        return latch;
    }

    void nanos() throws InterruptedException {
        latch.wait(5L, 6);
    }

    void viaThis() throws InterruptedException {
        this.latch.wait();
    }

    void viaStatic() throws InterruptedException {
        SHARED.wait();
    }

    void viaCall() throws InterruptedException {
        get().wait();
    }

    void parameter(CountDownLatch other) {
        other.notifyAll();
    }

    Runnable lambda() {
        return () -> {
            try {
                latch.wait();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        };
    }

    void split() throws InterruptedException {
        latch
            .wait(
                7L);
    }

    void asObject() throws InterruptedException {
        Object o = latch;
        o.wait();
    }

    void cast() throws InterruptedException {
        ((Object) latch).wait();
    }
}
