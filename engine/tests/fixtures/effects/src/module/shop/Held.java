package shop;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.locks.ReentrantLock;
import lib.Order;
import lib.OrderRepository;
import org.springframework.dao.OptimisticLockingFailureException;
import org.springframework.kafka.core.KafkaOperations;
import org.springframework.retry.annotation.Retryable;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.client.RestOperations;

@Service
public class Held {
    private final OrderRepository orders;
    private final RestOperations rest;
    private final KafkaOperations<String, Order> kafka;
    private final ReentrantLock lock = new ReentrantLock();

    public Held(OrderRepository orders, RestOperations rest, KafkaOperations<String, Order> kafka) {
        this.orders = orders;
        this.rest = rest;
        this.kafka = kafka;
    }

    public void open(long id) {
        Order found = orders.findById(id);
        if (found == null) {
            orders.save(new Order());
        }
    }

    @Transactional
    public void confirm(long id) {
        orders.findById(id);
        rest.getForObject("/confirm/" + id, String.class);
    }

    public void locked(long id) {
        lock.lock();
        try {
            rest.getForObject("/locked/" + id, String.class);
        } finally {
            lock.unlock();
        }
    }

    @Retryable(retryFor = OptimisticLockingFailureException.class)
    public void resend(Order order) {
        orders.save(order);
        kafka.send("orders", order);
    }

    public CompletableFuture<Order> later(long id) {
        return CompletableFuture.completedFuture(orders.findById(id));
    }

    public Order find(long id) {
        return orders.findById(id);
    }

    public CompletableFuture<Order> findAsync(long id) {
        return CompletableFuture.supplyAsync(() -> find(id));
    }

    public Order waits(long id) {
        return findAsync(id).join();
    }

    @Scheduled(fixedDelay = 1000)
    public void closeAll(List<Long> ids) {
        for (Long id : ids) {
            orders.save(orders.findById(id));
        }
    }
}
