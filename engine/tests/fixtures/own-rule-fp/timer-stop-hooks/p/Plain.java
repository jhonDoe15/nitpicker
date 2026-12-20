package p;

import static java.util.Objects.requireNonNull;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

class Plain implements AutoCloseable, Runnable {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();
    @Override public void close() { requireNonNull(this); }
    @Override public void run() { ticker.shutdown(); }
}

class Logged extends LibBase {
    private final ScheduledExecutorService pool = Executors.newScheduledThreadPool(1);
    @Override public void close() { log("closing"); }
    @Override public String toString() { pool.shutdown(); return ""; }
}
