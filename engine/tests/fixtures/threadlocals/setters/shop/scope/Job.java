package shop.scope;

import java.util.concurrent.Executor;

/** Cleared with null only in a lambda and an anonymous class, which may run on another thread: current is reported. */
public class Job {
    private static final ThreadLocal<Job> current = new ThreadLocal<>();

    public static void setCurrent(Job job) {
        current.set(job);
    }

    static void start(Executor executor) {
        setCurrent(new Job());
        executor.execute(() -> setCurrent(null));
        executor.execute(new Runnable() {
            @Override
            public void run() {
                setCurrent(null);
            }
        });
    }
}
