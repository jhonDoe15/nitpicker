package p;

import org.springframework.context.event.EventListener;
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.event.TransactionalEventListener;

public class Listeners {
    private final Mailer mailer = new Mailer();
    private Mailer injected;

    @Async
    @EventListener
    public void welcome(Signed event) {
        System.out.println(event.name);
    }

    @TransactionalEventListener
    public void afterCommit(Signed event) {
        injected.send(event.name);
    }
}
