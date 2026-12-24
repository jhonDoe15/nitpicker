package shop;

import jakarta.persistence.EntityManager;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import org.springframework.beans.factory.BeanFactory;
import org.springframework.context.ApplicationEventPublisher;
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionOperations;

@Transactional
public class Reported {
    private Orders orders;
    private Jobs jobs;
    private Tasks tasks;
    private EntityManager manager;
    private ExecutorService pool;
    private ApplicationEventPublisher events;
    private BeanFactory beans;

    public void savedRow() {
        Order saved = orders.save(new Order());
        tasks.byId(saved.getId());
    }

    public void madeRow() {
        Order order = new Order();
        order.setNote("new");
        orders.save(order);
        tasks.byId(order.getId());
    }

    public void savedTwice() {
        Order saved = orders.save(new Order());
        saved.setNote("numbered " + saved.getId());
        saved = orders.save(saved);
        tasks.byId(saved.getId());
    }

    public void built(Long customerId) {
        Order saved = orders.save(Order.builder().customerId(customerId).note("new").build());
        tasks.byId(saved.getId());
    }

    public void factory(String note) {
        Order saved = orders.save(Order.of(note));
        tasks.byRow(saved);
    }

    public void eitherNew(boolean empty) {
        Order order = empty ? new Order() : Order.of("new");
        orders.save(order);
        tasks.byId(order.getId());
    }

    public void foundOrNew(Long id) {
        Order order = orders.findById(id).orElseGet(Order::new);
        tasks.byId(orders.save(order).getId());
    }

    public void eitherFoundOrNew(Long id, boolean fresh) {
        Order order = fresh ? new Order() : orders.getReferenceById(id);
        tasks.byId(orders.save(order).getId());
    }

    public void foundOrBuilt(Long customerId) {
        Order order =
                orders.findByIdAndCustomerId(null, customerId)
                        .orElseGet(() -> Order.builder().customerId(customerId).build());
        order.setNote("new");
        orders.save(order);
        tasks.byId(order.getId());
    }

    public void foundOrDefault(Long id) {
        Order order = orders.findById(id).orElse(new Order());
        orders.save(order);
        tasks.byId(order.getId());
    }

    public void ownId() {
        String jobId = UUID.randomUUID().toString();
        jobs.save(new Job(jobId));
        tasks.job(jobId);
    }

    public void asText() {
        Order saved = orders.save(new Order());
        tasks.byText(String.valueOf(saved.getId()));
    }

    public void requestsAfterwards() {
        tasks.requestedLater(orders.save(new Order()).getId());
    }

    public void exists() {
        tasks.exists(orders.save(new Order()).getId());
    }

    public void ofCustomer(Long customerId) {
        Order saved = orders.save(new Order());
        tasks.ofCustomer(saved.getId(), customerId);
        tasks.customersOwn(customerId, saved.getId());
    }

    public void persisted() {
        Order order = new Order();
        manager.persist(order);
        tasks.reference(order.getId());
    }

    public void stage() {
        Order saved = orders.save(new Order());
        CompletableFuture.runAsync(() -> process(saved.getId()));
    }

    public void waitedFor() {
        Order saved = orders.save(new Order());
        CompletableFuture.runAsync(() -> process(saved.getId())).join();
    }

    public void executor() {
        Long id = orders.save(new Order()).getId();
        pool.submit(() -> orders.findById(id));
    }

    public void anonymous() {
        Order saved = orders.save(new Order());
        pool.execute(
                new Runnable() {
                    @Override
                    public void run() {
                        process(saved.getId());
                    }
                });
    }

    public void thread() {
        Order saved = orders.save(new Order());
        new Thread(() -> process(saved.getId())).start();
    }

    public void event() {
        Order saved = orders.save(new Order());
        events.publishEvent(new Events.Created("new", saved.getId()));
    }

    public void eventWithRow() {
        events.publishEvent(new Events.Added(orders.save(new Order())));
    }

    public void eventFilled() {
        Order saved = orders.save(new Order());
        Events.Filled event = new Events.Filled();
        event.setOrderId(saved.getId());
        events.publishEvent(event);
    }

    public void eventBeforeCommit() {
        events.publishEvent(new Events.Early(orders.save(new Order()).getId()));
    }

    public void throughBean() {
        Order saved = orders.save(new Order());
        beans.getBean(Reported.class).later(saved.getId());
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void ownTransaction() {
        tasks.byId(orders.save(new Order()).getId());
    }

    @Async
    public void later(Long id) {
        process(id);
    }

    private void process(Long id) {
        orders.findById(id).orElseThrow();
    }

    static class Template {
        private Orders orders;
        private Tasks tasks;
        private TransactionOperations transactions;

        void inTemplate() {
            transactions.executeWithoutResult(
                    status -> {
                        Order saved = orders.save(new Order());
                        tasks.byId(saved.getId());
                    });
        }
    }
}
