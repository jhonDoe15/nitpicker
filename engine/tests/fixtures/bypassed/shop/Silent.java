package shop;

import com.fasterxml.jackson.databind.ObjectMapper;
import java.time.Clock;
import java.util.Objects;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ScheduledExecutorService;
import okhttp3.OkHttpClient;

public class Silent {
    private final Clock clock;
    private final OkHttpClient http;
    private final ObjectMapper mapper;
    private final ScheduledExecutorService timer;
    private final ObjectMapper own = new ObjectMapper();
    private long startedAt;

    public Silent(Clock clock, OkHttpClient http, ObjectMapper mapper, ScheduledExecutorService timer) {
        this.clock = clock;
        this.http = http != null ? http : new OkHttpClient();
        this.mapper = Objects.requireNonNullElseGet(mapper, () -> new ObjectMapper());
        this.timer = timer;
    }

    public Silent() {
        this(Clock.systemUTC(), new OkHttpClient(), new ObjectMapper(), null);
    }

    long elapsed() {
        long start = System.currentTimeMillis();
        work();
        return System.currentTimeMillis() - start;
    }

    void begin() {
        startedAt = System.currentTimeMillis();
    }

    long age() {
        return System.currentTimeMillis() - startedAt;
    }

    void waitFor(long timeout) {
        long deadline = System.currentTimeMillis() + timeout;
        while (System.currentTimeMillis() < deadline) {
            work();
        }
    }

    Object canonical() {
        return new ObjectMapper().configure(null, true);
    }

    Object lazy() {
        return http != null ? http : new OkHttpClient();
    }

    void work() {
        CompletableFuture.runAsync(() -> {});
    }

    void timed() {
        long created = System.currentTimeMillis();
        work();
        finished("load", created);
        this.finished("again", System.currentTimeMillis());
    }

    private void finished(String step, long since) {
        long took = System.currentTimeMillis() - since;
    }

    static long now() {
        return System.currentTimeMillis();
    }
}
