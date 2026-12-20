package p;

import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

class ExternalWorker extends LibBase {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();
    @Override public void close() { stop(); }
    @Override protected void onShutdown() { ticker.shutdown(); }
}

class UnrelatedWorker extends LibBase {
    private final ScheduledExecutorService pool = Executors.newScheduledThreadPool(1);
    @Override public void close() { stop(); }
    @Override protected void onShutdown() { }
    private void drain() { pool.shutdown(); }
}
