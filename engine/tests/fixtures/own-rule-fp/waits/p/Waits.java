package p;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.function.Function;
import org.asynchttpclient.BoundRequestBuilder;
import org.asynchttpclient.ListenableFuture;
import org.asynchttpclient.Response;
import play.mvc.Controller;

public class Waits extends Controller {
    private static final int NO_TIMEOUT = -1;
    private static final int TEN_SECONDS = 10_000;
    private BoundRequestBuilder request;

    String clientDefault() throws Exception {
        ListenableFuture<Response> pending = request.execute();
        return pending.get().getResponseBody();
    }

    String helperReturnsClientFuture() throws Exception {
        return fetch().get().getResponseBody();
    }

    ListenableFuture<Response> fetch() {
        return request.execute();
    }

    String visibleTimeout(Requests requests) throws Exception {
        Promise<String> reply = requests.url("https://example.test").timeout("10s").getAsync();
        return reply.get();
    }

    String jdkClientWithoutTimeout(HttpClient client, HttpRequest call) throws Exception {
        return client.sendAsync(call, HttpResponse.BodyHandlers.ofString()).get().body();
    }

    String afterAwait(Promise<String> reply) throws Exception {
        await(reply);
        return reply.get();
    }

    String afterAwaitThroughGetter(Map.Entry<String, Promise<String>> entry) throws Exception {
        await(entry.getValue());
        return entry.getValue().get();
    }

    String awaitOfAnotherFuture(Promise<String> first, Promise<String> second) throws Exception {
        await(first);
        return second.get();
    }

    String awaitInABranch(Promise<String> reply, boolean ready) throws Exception {
        if (ready) {
            await(reply);
        }
        return reply.get();
    }

    String getBeforeAwait(Promise<String> reply) throws Exception {
        String value = reply.get();
        await(reply);
        return value;
    }

    void inItsOwnCallback(Promise<String> reply, CompletableFuture<String> target) {
        reply.onRedeem(done -> {
            try {
                target.complete(done.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    void anotherFutureInACallback(Promise<String> reply, Promise<String> other, CompletableFuture<String> target) {
        reply.onRedeem(done -> {
            try {
                target.complete(other.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    void eachFuture(List<Future<String>> futures, List<String> out) {
        futures.forEach(future -> {
            try {
                out.add(future.get());
            } catch (Exception e) {
                out.add(null);
            }
        });
    }

    void latchCountedDownInFinally(List<Runnable> tasks, ExecutorService pool) throws InterruptedException {
        CountDownLatch latch = new CountDownLatch(tasks.size());
        for (Runnable task : tasks) {
            pool.submit(() -> {
                try {
                    task.run();
                } finally {
                    latch.countDown();
                }
            });
        }
        latch.await();
    }

    void nestedWaitOnTheSamePool(ExecutorService pool) throws Exception {
        pool.submit(() -> pool.submit(() -> "inner").get()).get();
    }

    String reassignedAfterAwait(Promise<String> reply, Promise<String> other) throws Exception {
        await(reply);
        reply = other;
        return reply.get();
    }

    void valueOfAnotherStage(CompletableFuture<Future<String>> stage, CompletableFuture<String> target) {
        stage.whenComplete((inner, error) -> {
            try {
                target.complete(inner.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    String timeoutOnlyInsideTheTask(ExecutorService pool, Requests requests) throws Exception {
        return pool.submit(() -> requests.url("https://example.test").timeout("1s").getAsync().get()).get();
    }

    String boundedLocalReplaced(Requests requests, Promise<String> other, boolean retry) throws Exception {
        Promise<String> reply = requests.url("https://example.test").timeout("10s").getAsync();
        if (retry) {
            reply = other;
        }
        return reply.get();
    }

    String timeoutInTheChain(Requests requests) throws Exception {
        return requests.url("https://example.test").timeout("10s").getAsync().get();
    }

    String disabledClientTimeout() throws Exception {
        return request.setRequestTimeout(-1).execute().get().getResponseBody();
    }

    String zeroTimeout(Requests requests) throws Exception {
        return requests.url("https://example.test").timeout("0s").getAsync().get();
    }

    String unboundedStageAfterTheTimeout(Requests requests, Function<String, CompletableFuture<String>> lookup)
            throws Exception {
        return requests.url("https://example.test").timeout("10s").sendAsync().thenCompose(lookup).get();
    }

    String timeoutBeforeTheSend(Requests requests) throws Exception {
        return requests.url("https://example.test").timeout("10s").sendAsync().get();
    }

    String disabledByConstant() throws Exception {
        return request.setRequestTimeout(NO_TIMEOUT).execute().get().getResponseBody();
    }

    String namedPositiveConstant() throws Exception { // a name needs constant resolution from the engine
        return request.setRequestTimeout(TEN_SECONDS).execute().get().getResponseBody();
    }

    String computedTimeout(int seconds) throws Exception {
        return request.setRequestTimeout(seconds * 1000).execute().get().getResponseBody();
    }

    String isoTimeout(Requests requests) throws Exception {
        return requests.url("https://example.test").timeout("PT10S").getAsync().get();
    }

    void afterListener(Eventual<String> reply, CompletableFuture<String> target) {
        reply.addListener(done -> {
            try {
                target.complete(done.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    void listenerOnAnotherSource(Signals signals, CompletableFuture<String> target) {
        signals.addListener(done -> {
            try {
                target.complete(done.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    void reassignedInListener(Eventual<String> reply, Eventual<String> other, CompletableFuture<String> target) {
        reply.addListener(done -> {
            try {
                done = other;
                target.complete(done.get());
            } catch (Exception e) {
                target.completeExceptionally(e);
            }
        });
    }

    String hexZeroTimeout() throws Exception {
        return request.setRequestTimeout(0x0).execute().get().getResponseBody();
    }

    String binaryZeroTimeout() throws Exception {
        return request.setRequestTimeout(0b0).execute().get().getResponseBody();
    }
}
