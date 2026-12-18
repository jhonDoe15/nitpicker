package p;

import java.util.concurrent.Future;

public class Child extends AwaitBase {
    String afterInheritedAwait(Future<String> reply) throws Exception {
        await(reply);
        return reply.get();
    }
}
