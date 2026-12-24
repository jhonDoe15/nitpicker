package shop;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;

@Service
class Shop {
    private final Mailer mailer;
    private final Executor executor;

    Shop(Mailer mailer, Executor executor) {
        this.mailer = mailer;
        this.executor = executor;
    }

    void register(String user) {
        executor.execute(() -> mailer.welcome(user));
        executor.execute(() -> mailer.audit(user));
        mailer.audit(user);
    }

    void bill(String user) {
        CompletableFuture.runAsync(() -> mailer.invoice(user)).join();
    }

    void remind(String user) {
        new Thread(() -> mailer.reminder(user)).start();
    }
}
