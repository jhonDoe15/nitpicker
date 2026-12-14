package shop.netty;

import io.netty.util.concurrent.FastThreadLocal;

/** Clears every FastThreadLocal of the thread after each task. */
public class EventLoop {
    public void runTask(Runnable task) {
        try {
            task.run();
        } finally {
            FastThreadLocal.removeAll();
        }
    }
}
