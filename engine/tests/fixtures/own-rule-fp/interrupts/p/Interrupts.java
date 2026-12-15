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
    private volatile boolean alive = true;
    private volatile boolean dozing = true;
    private volatile Conduit conduit;
    private boolean open = true;
    private final AtomicBoolean halting = new AtomicBoolean();

    interface Pledge<V> extends Future<V> {
        void whenSettled(Consumer<Pledge<V>> action);
    }

    interface Conduit {
        boolean isOpen();
        String receive() throws InterruptedException;
    }

    void stop() {
        alive = false;
        halting.set(true);
    }

    void stopsPool(ExecutorService galley) {
        galley.shutdown();
        try {
            if (!galley.awaitTermination(20, TimeUnit.SECONDS)) {
                galley.shutdownNow();
            }
        } catch (InterruptedException e) {
            galley.shutdownNow();
        }
    }

    void waitsForPool(ExecutorService galley) {
        galley.shutdown();
        try {
            galley.awaitTermination(20, TimeUnit.SECONDS);
        } catch (InterruptedException e) { // reported: nothing cancels the work
            LOG.warn("stirred during the wait", e);
        }
    }

    void cancelsTask(Future<?> job) {
        try {
            job.get();
        } catch (InterruptedException e) {
            job.cancel(true);
        } catch (ExecutionException e) {
            throw new IllegalStateException(e);
        }
    }

    void cancelsChildInInterruptLoop(ExecutorService galley) {
        while (!Thread.currentThread().isInterrupted()) {
            Future<?> offspring = galley.submit(this::peek);
            try {
                offspring.get();
            } catch (InterruptedException e) { // reported: cancelling the child leaves this loop spinning
                offspring.cancel(true);
            } catch (ExecutionException e) {
                LOG.warn("offspring stumbled", e);
            }
        }
    }

    void sleepsUntilStopped() {
        while (alive) {
            try {
                Thread.sleep(1000);
                peek();
            } catch (InterruptedException e) {
                LOG.debug("stirred", e);
            }
        }
    }

    void sleepsUntilAtomicStop() {
        while (!halting.get()) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) {
                LOG.debug("stirred", e);
            }
        }
    }

    void sleepsOnUnsetFlag() {
        while (dozing) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: nothing ever clears the flag
                LOG.debug("stirred", e);
            }
        }
    }

    void pumpsLink() {
        while (conduit.isOpen()) {
            try {
                LOG.info(conduit.receive());
            } catch (InterruptedException e) { // reported: a volatile collaborator is not a stop flag
                LOG.warn("nudged");
            }
        }
    }

    void sleepsUntilInterrupted() {
        while (!Thread.currentThread().isInterrupted()) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: the loop only stops on the flag this clears
                LOG.debug("stirred", e);
            }
        }
    }

    void sleepsOnPlainField() {
        while (open) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: no other thread is sure to see the field change
                LOG.debug("stirred", e);
            }
        }
    }

    void sleepsOnLocalFlag() {
        boolean alive = true;
        while (alive) {
            try {
                Thread.sleep(1000);
            } catch (InterruptedException e) { // reported: a local of the field's name, nobody else can stop it
                LOG.debug("stirred", e);
            }
        }
    }

    interface Trapdoor {
        void cancel(boolean refund);
    }

    void cancelsOrder(Trapdoor trapdoor) {
        try {
            Thread.sleep(1000);
        } catch (InterruptedException e) { // reported: cancelling an order does not stop this thread's work
            trapdoor.cancel(true);
        }
    }

    void forwardsDone(Pledge<String> pledge, CompletableFuture<String> basin) {
        pledge.whenSettled(settled -> {
            try {
                basin.complete(settled.get());
            } catch (InterruptedException e) { // reported: this rule cannot tell the settled future apart
                LOG.warn("settled already", e);
            } catch (ExecutionException e) {
                basin.completeExceptionally(e.getCause());
            }
        });
    }

    String handle(Future<String> answer) throws ExecutionException {
        try {
            return answer.get();
        } catch (InterruptedException e) { // reported: a request path loses the interrupt
            LOG.warn("nudged", e);
            return null;
        }
    }

    private void peek() {}

    static class Drainer extends Thread {
        private final BlockingQueue<Runnable> inbox;

        Drainer(BlockingQueue<Runnable> inbox) {
            this.inbox = inbox;
        }

        @Override
        public void run() {
            try {
                while (true) {
                    inbox.take().run();
                }
            } catch (InterruptedException e) {
                LOG.info("drainer winding down");
            }
        }
    }

    static class Taker extends Thread {
        private final BlockingQueue<Runnable> inbox;

        Taker(BlockingQueue<Runnable> inbox) {
            this.inbox = inbox;
        }

        @Override
        public void run() {
            while (true) {
                try {
                    inbox.take().run();
                } catch (InterruptedException e) {
                    return;
                }
            }
        }
    }

    static class Breaker extends Thread {
        private final BlockingQueue<Runnable> inbox;

        Breaker(BlockingQueue<Runnable> inbox) {
            this.inbox = inbox;
        }

        @Override
        public void run() {
            while (true) {
                try {
                    inbox.take().run();
                } catch (InterruptedException e) {
                    break;
                }
            }
        }
    }

    static class Looper implements Runnable {
        private final BlockingQueue<Runnable> inbox;

        Looper(BlockingQueue<Runnable> inbox) {
            this.inbox = inbox;
        }

        @Override
        public void run() {
            while (true) {
                try {
                    inbox.take().run();
                } catch (InterruptedException e) { // reported: a caller of run() carries on without the flag
                    return;
                }
            }
        }
    }

    static class Napper extends Thread {
        @Override
        public void run() {
            try {
                Thread.sleep(10);
            } catch (InterruptedException e) { // reported: no loop ended, the thread runs on without the flag
                LOG.info("nudged");
            }
            LOG.info("finished");
        }
    }
}
