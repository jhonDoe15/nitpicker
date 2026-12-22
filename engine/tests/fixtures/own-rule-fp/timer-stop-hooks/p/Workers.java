package p;

import java.util.Timer;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

abstract class BaseWorker implements AutoCloseable {
    public void destroy() { stop(); }
    public final void stop() { onShutdown(); }
    protected abstract void onShutdown();
    public void close() { }
}

class PollingWorker extends BaseWorker {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();
    @Override public void close() { stop(); }
    @Override protected void onShutdown() { ticker.shutdown(); }
}

abstract class IdleBase implements AutoCloseable {
    public void close() { }
    protected void onShutdown() { }
}

class IdleWorker extends IdleBase {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();
    @Override public void close() { super.close(); }
    @Override protected void onShutdown() { ticker.shutdown(); }
}

class SilentWorker extends BaseWorker {
    private final Timer timer = new Timer(true);
    @Override public void close() { }
    @Override protected void onShutdown() { timer.cancel(); }
}
