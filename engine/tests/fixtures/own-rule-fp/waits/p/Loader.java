package p;

import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/** An enum with its own await that gives up after a second. */
public enum Loader {
    INSTANCE;

    static void await(Future<String> future) throws Exception {
        try {
            future.get(1, TimeUnit.SECONDS);
        } catch (TimeoutException e) {
            return;
        }
    }

    String afterOwnAwait(Future<String> reply) throws Exception {
        await(reply);
        return reply.get();
    }
}
