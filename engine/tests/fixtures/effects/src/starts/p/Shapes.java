package p;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executor;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.TimeUnit;
import org.springframework.core.task.AsyncTaskExecutor;
import org.springframework.core.task.SyncTaskExecutor;
import org.springframework.scheduling.annotation.Async;

public class Shapes {
    private Mailer mailer;
    private Sender sender;
    private Work work;
    private ExecutorService pool;
    private AsyncTaskExecutor spring;
    private Shapes self;
    private Map<String, Runnable> later;
    private final Mailer plain = new Mailer();
    private final Executor direct = Runnable::run;
    private final Executor sync = new SyncTaskExecutor();

    @Async
    public void own() {
        System.out.println();
    }

    public Runnable returned(String name) {
        return () -> mailer.send(name);
    }

    public void mapped(String name) {
        later.put(name, () -> mailer.send(name));
    }

    public void unused(String name) {
        ignore(() -> mailer.send(name));
    }

    private void ignore(Runnable task) {}

    public void local(String name) {
        Runnable task = () -> mailer.send(name);
    }

    public Runnable anonymous() {
        return new Runnable() {
            @Override
            public void run() {
                own();
            }
        };
    }

    public void alias() {
        Shapes me = this;
        pool.execute(() -> me.own());
    }

    public void injected() {
        self.own();
    }

    public void plainObject(String name) {
        plain.send(name);
    }

    public void sameThread(String name) {
        direct.execute(() -> System.out.println(name));
        sync.execute(() -> System.out.println(name));
        CompletableFuture.runAsync(() -> System.out.println(name), Runnable::run);
    }

    public void helperLatched(String name) throws InterruptedException {
        CountDownLatch done = new CountDownLatch(1);
        startOne(done);
        done.await();
    }

    private void startOne(CountDownLatch done) {
        pool.execute(done::countDown);
    }

    public void awaited(String name) throws InterruptedException {
        startOne(new CountDownLatch(1));
        pool.awaitTermination(1, TimeUnit.DAYS);
    }

    public void passedOn() {
        await(CompletableFuture.runAsync(() -> System.out.println(), pool));
    }

    private static void await(CompletableFuture<?> running) {
        running.join();
    }

    private List<CompletableFuture<String>> many(List<String> names) {
        List<CompletableFuture<String>> all = new ArrayList<>();
        for (String name : names) {
            all.add(mailer.deliver(name));
        }
        return all;
    }

    public void manyJoined(List<String> names) {
        CompletableFuture.allOf(many(names).toArray(CompletableFuture[]::new)).join();
    }

    private CompletableFuture<String> composed(String name) {
        return CompletableFuture.completedFuture(name).thenCompose(mailer::deliver);
    }

    public void composedJoined(String name) {
        composed(name).join();
    }

    public void allButNotWaited(String name) {
        CompletableFuture.allOf(mailer.deliver(name), mailer.deliver(name));
    }

    public void references(List<String> names) {
        names.forEach(mailer::send);
    }

    public void poolReference(List<Runnable> tasks) {
        tasks.forEach(pool::execute);
    }

    public void springSubmit() {
        spring.submit(() -> System.out.println());
    }

    public void interfaceAnnotated() {
        sender.post();
    }

    public void everyImplementation() {
        work.run();
    }

    public void namedTask() {
        pool.execute(new Job());
    }
}
