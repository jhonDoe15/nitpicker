package shop.scope;

import java.util.concurrent.Executor;

/** Cleared with null only in a lambda and an anonymous class, which may run on another thread: pulse is reported. */
public class Sprinkler {
    private static final ThreadLocal<Sprinkler> pulse = new ThreadLocal<>();

    public static void cue(Sprinkler sprinkler) {
        pulse.set(sprinkler);
    }

    static void water(Executor executor) {
        cue(new Sprinkler());
        executor.execute(() -> cue(null));
        executor.execute(new Runnable() {
            @Override
            public void run() {
                cue(null);
            }
        });
    }
}
