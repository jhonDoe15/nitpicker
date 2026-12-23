package p;

import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.SynchronousQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.core.task.TaskExecutor;
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;

@Service
public class Pooled {
    private final ExecutorService four = Executors.newFixedThreadPool(4);
    private final ExecutorService one = Executors.newSingleThreadExecutor();
    private final ExecutorService cached = Executors.newCachedThreadPool();
    private final ExecutorService queued =
            new ThreadPoolExecutor(3, 9, 1, TimeUnit.SECONDS, new LinkedBlockingQueue<>());
    private final ExecutorService direct = new ThreadPoolExecutor(3, 9, 1, TimeUnit.SECONDS, new SynchronousQueue<>());
    private final ExecutorService sized;
    private final ExecutorService imports;
    private Pooled self;

    @Autowired
    @Qualifier("reports")
    private TaskExecutor wired;

    @Autowired
    private TaskExecutor inCaller;

    @Autowired
    private TaskExecutor profiled;

    public Pooled(int threads, @Qualifier("imports") ExecutorService given) {
        this.sized = Executors.newFixedThreadPool(threads);
        this.imports = given;
    }

    public void four() {
        four.execute(() -> {});
    }

    public void awaited() throws Exception {
        four.submit(() -> {}).get();
    }

    public void one() {
        one.execute(() -> {});
    }

    public void cached() {
        cached.execute(() -> {});
    }

    public void queued() {
        queued.execute(() -> {});
    }

    public void direct() {
        direct.execute(() -> {});
    }

    public void sized() {
        sized.execute(() -> {});
    }

    public void imports() {
        imports.execute(() -> {});
    }

    public void wired() {
        wired.execute(() -> {});
    }

    public void inCaller() {
        inCaller.execute(() -> {});
    }

    public void profiled() {
        profiled.execute(() -> {});
    }

    public void named() {
        self.onReports();
    }

    public void synchronous() {
        self.onCaller();
    }

    @Async("reports")
    public void onReports() {}

    @Async("inCaller")
    public void onCaller() {}
}
