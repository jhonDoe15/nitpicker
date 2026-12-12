package shop;

import lib.OrderRepository;
import org.springframework.scheduling.annotation.Async;

public class Mailer {
    private final OrderRepository orders;

    public Mailer(OrderRepository orders) {
        this.orders = orders;
    }

    @Async
    public void notifyLater(long id) {
        orders.findById(id);
    }

    public void notifyNow(long id) {
        orders.findById(id);
    }
}
