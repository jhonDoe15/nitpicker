import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.SynchronousQueue;

public class TallyQueue {
    private final SynchronousQueue<String> handoff = new SynchronousQueue<>();
    private final LinkedBlockingQueue<String> pending = new LinkedBlockingQueue<>();

    public synchronized void hand(String item) throws InterruptedException { // R
        handoff.put(item);
    }

    public synchronized void queue(String item) throws InterruptedException { // R
        pending.put(item);
    }
}
