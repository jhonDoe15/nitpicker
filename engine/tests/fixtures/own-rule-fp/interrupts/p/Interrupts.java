package p;

import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Each harmless interrupt catch sits next to the real defect it looks like; the real ones say "reported". */
public class Interrupts {
    private static final Logger LOG = LoggerFactory.getLogger(Interrupts.class);
    private volatile boolean running = true;
    private boolean open = true;
    private final AtomicBoolean stopping = new AtomicBoolean();

    interface Promise<V> extends Future<V> {
        void onRedeem(Consumer<Promise<V>> action);
    }

    void stopsPool(ExecutorService pool) {
        pool.shutdown();
        try {
            if (!pool.awaitTermination(20, TimeUnit.SECONDS)) {
                pool.shutdownNow();
            }
        } catch (InterruptedException e) {
            pool.shutdownNow();
        }
    }

    void waitsForPool(ExecutorService pool) {
        pool.shutdown();
        try {
            pool.awaitTermination(20, TimeUnit.SECONDS);
        } catch (InterruptedException e) { // reported: nothing cancels the work
            LOG.warn("interrupted while waiting", e);
        }
    }

    void cancelsTask(Future<?> task) {
        try {
            task.get();
        } catch (InterruptedException e) {
            task.cancel(true);
        } catch (ExecutionException e) {
            throw new IllegalStateException(e);
        }
    }

    void sleepsUntilStopped() {
        while (running) {
            try {
                Thread.sleep(1000);
                poll();
            } catch (InterruptedException e) {
                LOG.debug("woken", e);
            }
        }
    }

    void sleepsUntilAtomicStop() {
        while (!stopping.get()) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) {
                LOG.debug("woken", e);
            }
        }
    }

    void sleepsUntilInterrupted() {
        while (!Thread.currentThread().isInterrupted()) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: the loop only stops on the flag this clears
                LOG.debug("woken", e);
            }
        }
    }

    void sleepsOnBothFlags() {
        while (running && !Thread.currentThread().isInterrupted()) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: the flag the loop reads is cleared
                LOG.debug("woken", e);
            }
        }
    }

    void sleepsOnPlainField() {
        while (open) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: no other thread is sure to see the field change
                LOG.debug("woken", e);
            }
        }
    }

    void sleepsOnLocalFlag() {
        boolean running = true;
        while (running) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: a local of the field's name, nobody else can stop it
                LOG.debug("woken", e);
            }
        }
    }

    interface Order {
        void cancel(boolean refund);
    }

    void cancelsOrder(Order order) {
        try {
            Thread.sleep(1000);
        } catch (InterruptedException e) { // reported: cancelling an order does not stop this thread's work
            order.cancel(true);
        }
    }

    void forwardsDone(Promise<String> promise, CompletableFuture<String> target) {
        promise.onRedeem(done -> {
            try {
                target.complete(done.get());
            } catch (InterruptedException e) {
                LOG.warn("cannot happen, the promise is redeemed", e);
            } catch (ExecutionException e) {
                target.completeExceptionally(e.getCause());
            }
        });
    }

    void waitsForOther(Promise<String> promise, Future<String> other, CompletableFuture<String> target) {
        promise.onRedeem(done -> {
            try {
                target.complete(other.get());
            } catch (InterruptedException e) { // reported: the other future can still be running
                LOG.warn("interrupted", e);
            } catch (ExecutionException e) {
                target.completeExceptionally(e.getCause());
            }
        });
    }

    String handle(Future<String> reply) throws ExecutionException {
        try {
            return reply.get();
        } catch (InterruptedException e) { // reported: a request path loses the interrupt
            LOG.warn("interrupted", e);
            return null;
        }
    }

    private void poll() {}

    static class Worker extends Thread {
        private final BlockingQueue<Runnable> queue;

        Worker(BlockingQueue<Runnable> queue) {
            this.queue = queue;
        }

        @Override
        public void run() {
            try {
                while (true) {
                    queue.take().run();
                }
            } catch (InterruptedException e) {
                LOG.info("worker stopping");
            }
        }
    }

    static class Looper implements Runnable {
        private final BlockingQueue<Runnable> queue;

        Looper(BlockingQueue<Runnable> queue) {
            this.queue = queue;
        }

        @Override
        public void run() {
            try {
                while (true) {
                    queue.take().run();
                }
            } catch (InterruptedException e) { // reported: a caller of run() carries on without the flag
                LOG.info("looper stopping");
            }
        }
    }

    static class Napper implements Runnable {
        @Override
        public void run() {
            try {
                Thread.sleep(10);
            } catch (InterruptedException e) { // reported: no loop ended, the pool thread loses the flag
                LOG.info("interrupted");
            }
            LOG.info("done");
        }
    }
}
