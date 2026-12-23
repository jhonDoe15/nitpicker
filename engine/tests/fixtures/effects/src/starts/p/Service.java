package p;

import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.springframework.context.ApplicationEventPublisher;
import org.springframework.core.task.SyncTaskExecutor;

public class Service {
    private Mailer mailer;
    private Notifier notifier;
    private Auditor auditor;
    private ExecutorService pool;
    private SyncTaskExecutor inline;
    private ApplicationEventPublisher events;
    private Runnable kept;

    public void register(String name) {
        helper(name);
    }

    private void helper(String name) {
        mailer.send(name);
    }

    public void announce(String name) {
        notifier.note(name);
    }

    public void audit(String name) {
        auditor.audit(name);
    }

    public void queue(String name) {
        pool.execute(() -> mailer.sendFromInside(name));
    }

    public void stage(String name) {
        CompletableFuture.runAsync(() -> System.out.println(name), pool);
    }

    public void thread(String name) {
        new Thread(() -> System.out.println(name)).start();
    }

    public void publish(String name) {
        events.publishEvent(new Signed(name));
    }

    public CompletableFuture<String> hand(String name) {
        return mailer.deliver(name);
    }

    public void drop(String name) {
        hand(name);
    }

    public String waitFor(String name) {
        return hand(name).join();
    }

    public void waitedHere(String name) {
        mailer.deliver(name).join();
    }

    public void fanOut(List<String> names) {
        CompletableFuture.allOf(names.stream().map(mailer::deliver).toArray(CompletableFuture[]::new)).join();
    }

    public void fanOutByLambda(List<String> names) {
        CompletableFuture.allOf(names.stream().map(name -> mailer.deliver(name)).toArray(CompletableFuture[]::new))
                .join();
    }

    public List<CompletableFuture<String>> fanOutKept(List<String> names) {
        return names.stream().map(name -> mailer.deliver(name)).toList();
    }

    public void latched(String name) throws InterruptedException {
        CountDownLatch done = new CountDownLatch(1);
        pool.execute(done::countDown);
        done.await();
    }

    public void closed(String name) {
        try (ExecutorService own = Executors.newSingleThreadExecutor()) {
            own.submit(() -> System.out.println(name));
        }
    }

    public void all(List<Callable<String>> tasks) throws InterruptedException {
        pool.invokeAll(tasks);
    }

    public void inline(String name) {
        inline.execute(() -> System.out.println(name));
    }

    public void made(String name) {
        new Mailer().send(name);
    }

    public void keep(String name) {
        kept = () -> mailer.send(name);
    }

    public void onFailure(String name) {
        try {
            System.out.println(name);
        } catch (RuntimeException failed) {
            mailer.send(name);
        }
    }
}
