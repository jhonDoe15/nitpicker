package p;

public abstract class LibBase implements AutoCloseable {
    public void close() { stop(); }
    public final void stop() { onShutdown(); }
    protected abstract void onShutdown();
}
