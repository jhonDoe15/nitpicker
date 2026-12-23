import static org.awaitility.Awaitility.await;

import java.util.Queue;
import java.util.concurrent.Callable;
import org.junit.Test;
import org.springframework.test.web.client.MockRestServiceServer;
import org.springframework.test.web.client.RequestMatcher;

public class HeldTest {
    Queue<String> queue;
    MockRestServiceServer server;
    Matchers matchers;

    @Test public void nestedReturns() {
        await().until(() -> { if (queue.isEmpty()) { return true; } return false; });
    }

    @Test public void heldCondition() {
        Callable<Boolean> ready = queue::isEmpty;
        await().until(ready);
    }

    @Test public void heldMatcher() {
        server.expect(matchers.order);
    }

    @Test public void suppliedValue() {
        await().until(() -> queue.size(), size -> size == 0);
    }

    @Test public void constantSupplier() {
        await().until(() -> 5, value -> value == 6);
    }

    @Test public void constantBranches() {
        await().until(() -> { if (2 > 1) { return true; } return false; });
    }

    @Test public void heldElsewhere() {
        Object ready = queue;
        ignore(ready);
    }

    @Test public void returnsInNestedLambda() {
        await().until(() -> { Callable<Boolean> inner = () -> queue.isEmpty(); return true; });
    }

    @Test public void branchAroundTheWait() {
        if (queue != null) { await().until(() -> { return true; }); }
    }

    private void ignore(Object value) {}

    static class Matchers {
        RequestMatcher order;
    }
}
