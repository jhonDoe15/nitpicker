package p;

import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/** Declares its own await, which gives up after a second, so a later get can still hang. */
public class OwnAwait {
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
