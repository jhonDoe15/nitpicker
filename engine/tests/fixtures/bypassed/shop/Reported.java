package shop;

import com.fasterxml.jackson.databind.ObjectMapper;
import java.time.Clock;
import java.util.Date;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import okhttp3.OkHttpClient;

public class Reported {
    private final Clock clock;
    private final Random random;
    private final Executor executor;
    private final OkHttpClient http;
    private final ObjectMapper mapper;

    public Reported(Clock clock, Random random, Executor executor, OkHttpClient http, ObjectMapper mapper) {
        this.clock = clock;
        this.random = random;
        this.executor = executor;
        this.http = http;
        this.mapper = java.util.Objects.requireNonNull(mapper);
    }

    long cutoff(java.time.Duration ttl) {
        long now = System.currentTimeMillis();
        return now - ttl.toMillis();
    }

    Date stamp() {
        return new Date();
    }

    double jitter() {
        return Math.random();
    }

    void load() {
        CompletableFuture.supplyAsync(() -> 1);
        CompletableFuture.supplyAsync(() -> 1, executor).thenApplyAsync(value -> value);
    }

    Object call() {
        return new OkHttpClient().newCall(null);
    }

    Object parse(String text) throws Exception {
        return new ObjectMapper().readTree(text);
    }

    void touch() {
        long seen = System.currentTimeMillis();
        save(seen);
    }

    private void save(long at) {
        executor.execute(() -> mapper.valueToTree(at));
    }
}
