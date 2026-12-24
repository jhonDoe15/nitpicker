package shop;

import org.springframework.context.event.EventListener;
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.event.TransactionPhase;
import org.springframework.transaction.event.TransactionalEventListener;

public class Listeners {
    private Orders orders;

    @Async
    @EventListener
    public void created(Events.Created event) {
        orders.findById(event.orderId()).orElseThrow();
    }

    @Async
    @EventListener
    public void added(Events.Added event) {
        orders.findById(event.order().getId()).orElseThrow();
    }

    @Async
    @EventListener
    public void filled(Events.Filled event) {
        orders.findById(event.getOrderId()).orElseThrow();
    }

    @Async
    @TransactionalEventListener(phase = TransactionPhase.BEFORE_COMMIT)
    public void early(Events.Early event) {
        orders.findById(event.orderId()).orElseThrow();
    }

    @Async
    @TransactionalEventListener
    public void afterCommit(Events.AfterCommit event) {
        orders.findById(event.orderId()).orElseThrow();
    }

    @Async
    @EventListener(condition = "#event.kind == 'large'")
    public void sometimes(Events.Sometimes event) {
        orders.findById(event.orderId()).orElseThrow();
    }

    @EventListener
    public void inCaller(Events.InCaller event) {
        orders.findById(event.orderId()).orElseThrow();
    }
}
