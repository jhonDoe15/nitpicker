package shop.scope;

import java.util.concurrent.Executor;

/** Cleared with null only in a lambda and an anonymous class, which may run on another thread: route is reported. */
public class Courier {
    private static final ThreadLocal<Courier> route = new ThreadLocal<>();

    public static void assign(Courier courier) {
        route.set(courier);
    }

    static void dispatch(Executor executor) {
        assign(new Courier());
        executor.execute(() -> assign(null));
        executor.execute(new Runnable() {
            @Override
            public void run() {
                assign(null);
            }
        });
    }
}
