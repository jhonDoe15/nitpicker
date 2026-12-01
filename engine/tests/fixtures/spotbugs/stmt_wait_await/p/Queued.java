package p;

import java.util.concurrent.locks.AbstractQueuedLongSynchronizer;
import java.util.concurrent.locks.AbstractQueuedSynchronizer;

public class Queued {
    void wait(AbstractQueuedSynchronizer.ConditionObject condition) throws InterruptedException {
        condition.wait();
    }

    void waitTimed(AbstractQueuedSynchronizer.ConditionObject condition) throws InterruptedException {
        condition.wait(10L);
    }

    void notify(AbstractQueuedSynchronizer.ConditionObject condition) {
        condition.notify();
    }

    void notifyAll(AbstractQueuedSynchronizer.ConditionObject condition) {
        condition.notifyAll();
    }

    void waitLong(AbstractQueuedLongSynchronizer.ConditionObject condition) throws InterruptedException {
        condition.wait();
    }

    void notifyLong(AbstractQueuedLongSynchronizer.ConditionObject condition) {
        condition.notifyAll();
    }

    void synchronizer(AbstractQueuedSynchronizer sync) throws InterruptedException {
        sync.wait();
    }
}
