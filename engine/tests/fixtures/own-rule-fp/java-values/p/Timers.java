package p;

import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

class Base {
    private ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();

    public void close() {
        ticker.shutdown();
    }
}

class Shadowing extends Base implements AutoCloseable {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor(); // reported

    public void close() {
        super.close();
    }
}

class Template {
    public void close() {
        release();
    }

    protected void release() {
    }
}

class Releasing extends Template implements AutoCloseable {
    private final ScheduledExecutorService ticker = Executors.newSingleThreadScheduledExecutor();

    public void close() {
        super.close();
    }

    @Override
    protected void release() {
        ticker.shutdown();
    }
}
