package p;

import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import org.springframework.scheduling.concurrent.ThreadPoolTaskExecutor;

public class Tricky {
    private final ExecutorService filling =
            new ThreadPoolExecutor(1, 9, 1, TimeUnit.SECONDS, new ArrayBlockingQueue<>(1));
    private final ExecutorService capped =
            new ThreadPoolExecutor(1, 9, 1, TimeUnit.SECONDS, new LinkedBlockingQueue<>(5));
    private final ThreadPoolTaskExecutor later = new ThreadPoolTaskExecutor();
    private final ExecutorService either;
    private final ExecutorService four = Executors.newFixedThreadPool(4);
    protected ExecutorService replaced = Executors.newSingleThreadExecutor();
    protected final ExecutorService shared = Executors.newFixedThreadPool(2);
    private CompletableFuture<String> ready;

    public Tricky(ExecutorService given) {
        this.either = given != null ? given : Executors.newFixedThreadPool(2);
    }

    public void grow() {
        later.setCorePoolSize(10);
    }

    public void filling() {
        filling.execute(() -> {});
    }

    public void capped() {
        capped.execute(() -> {});
    }

    public void later() {
        later.execute(() -> {});
    }

    public void either() {
        either.execute(() -> {});
    }

    public void orGiven(ExecutorService given) {
        (given != null ? given : four).execute(() -> {});
    }

    public void conditionally(boolean fast) {
        ThreadPoolTaskExecutor pool = new ThreadPoolTaskExecutor();
        if (fast) {
            pool.setCorePoolSize(10);
        }
        pool.execute(() -> {});
    }

    public void replaced() {
        replaced.execute(() -> {});
    }

    public void onStage() {
        ready.thenRunAsync(() -> {});
    }

    public static class Sub extends Tricky {
        public Sub() {
            super(null);
            replaced = Executors.newFixedThreadPool(16);
        }

        public void inherited() {
            shared.execute(() -> {});
        }
    }

    public void shared() {
        shared.execute(() -> {});
    }
}
