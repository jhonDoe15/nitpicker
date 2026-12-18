import static java.time.Duration.ofSeconds;
import static org.awaitility.Awaitility.await;
import static org.springframework.test.web.client.match.MockRestRequestMatchers.anything;
import static org.springframework.test.web.client.match.MockRestRequestMatchers.requestTo;

import java.util.Queue;
import org.junit.Test;
import org.springframework.test.web.client.MockRestServiceServer;

public class LibraryTest {
    Queue<String> queue;
    MockRestServiceServer server;

    @Test public void drains() {
        await().atMost(ofSeconds(5)).until(() -> queue.isEmpty());
    }

    @Test public void byReference() {
        await().until(queue::isEmpty);
    }

    @Test public void retries() {
        await().untilAsserted(this::requireEmpty);
    }

    @Test public void matchesRequest() {
        server.expect(requestTo("/orders"));
    }

    @Test public void verifies() {
        server.verify();
    }

    @Test public void constant() {
        await().until(() -> true);
    }

    @Test public void constantBlock() {
        await().until(() -> { return 2 > 1; });
    }

    @Test public void noMatcher() {
        server.expect(request -> {});
    }

    @Test public void unrelated() {
        until(() -> queue.isEmpty());
    }

    @Test public void emptyRetry() {
        await().untilAsserted(() -> {});
    }

    @Test public void retriesBlock() {
        await().untilAsserted(() -> { requireEmpty(); });
    }

    @Test public void dynamicBlock() {
        await().until(() -> { return queue.isEmpty(); });
    }

    @Test public void retriesPlainCall() {
        await().untilAsserted(() -> queue.isEmpty());
    }

    @Test public void retriesPrint() {
        await().untilAsserted(() -> System.out.println("x"));
    }

    @Test public void retriesPrintBlock() {
        await().untilAsserted(() -> { System.out.println("x"); });
    }

    @Test public void retriesThrow() {
        await().untilAsserted(() -> { throw new IllegalStateException(); });
    }

    @Test public void matchesAnything() {
        server.expect(anything());
    }

    private void requireEmpty() {
        if (!queue.isEmpty()) throw new AssertionError();
    }

    private void until(Runnable action) {}
}
