package p;

import java.util.concurrent.CompletableFuture;
import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.EnableAsync;

@EnableAsync
public class Mailer {
    @Async
    public void send(String to) {
        System.out.println(to);
    }

    @Async("mailPool")
    public CompletableFuture<String> deliver(String to) {
        return CompletableFuture.completedFuture(to);
    }

    public void sendFromInside(String to) {
        send(to);
    }
}
