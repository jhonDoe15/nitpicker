package shop;

import java.time.Instant;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.springframework.beans.BeanUtils;
import org.springframework.context.ApplicationEventPublisher;
import org.springframework.scheduling.TaskScheduler;
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionOperations;
import org.springframework.transaction.support.TransactionSynchronization;
import org.springframework.transaction.support.TransactionSynchronizationManager;

@Transactional
public class Silent {
    private Orders orders;
    private Jobs jobs;
    private Tasks tasks;
    private ApplicationEventPublisher events;
    private TaskScheduler scheduler;
    private AfterCommitExecutor afterCommit;

    public void changed(Long id) {
        Order order = orders.findById(id).orElseThrow();
        order.setNote("changed");
        tasks.byId(orders.save(order).getId());
    }

    public void given(Order order) {
        tasks.byId(orders.save(order).getId());
    }

    public void foundOrNamed(Long id) {
        Order order = orders.findById(id).orElseGet(Order::new);
        order.setId(id);
        tasks.byId(orders.save(order).getId());
    }

    public void foundOrBuilt(Long id) {
        Order order = orders.findById(id).orElseGet(() -> Order.builder().id(id).build());
        tasks.byId(orders.save(order).getId());
    }

    public void replaced(Long id) {
        Order order = new Order();
        order.setId(id);
        tasks.byId(orders.save(order).getId());
    }

    public void madeAndReplaced(Long id) {
        Order order = Order.of("new");
        order.setId(id);
        tasks.byId(orders.save(order).getId());
    }

    public void eitherReplaced(Long id, boolean empty) {
        Order order = empty ? new Order() : Order.of("new");
        order.setId(id);
        tasks.byId(orders.save(order).getId());
    }

    public void replacedByBuilder(Long id) {
        tasks.byId(orders.save(Order.builder().id(id).build()).getId());
    }

    public void copied(Order known) {
        tasks.byId(orders.save(known.toBuilder().note("changed").build()).getId());
    }

    public void copiedByName(Object form) {
        Order order = new Order();
        BeanUtils.copyProperties(form, order);
        tasks.byId(orders.save(order).getId());
    }

    public void givenId(String jobId) {
        jobs.save(new Job(jobId));
        tasks.job(jobId);
    }

    public void anotherId() {
        jobs.save(new Job(UUID.randomUUID().toString()));
        tasks.job(UUID.randomUUID().toString());
    }

    public void startedFirst(Long id) {
        Order order = new Order();
        tasks.byId(order.getId());
        orders.save(order);
    }

    public void otherBranch(boolean dry) {
        Order order = new Order();
        if (dry) {
            tasks.byId(order.getId());
        } else {
            orders.save(order);
        }
    }

    public void synchronization() {
        Order saved = orders.save(new Order());
        TransactionSynchronizationManager.registerSynchronization(
                new TransactionSynchronization() {
                    @Override
                    public void afterCommit() {
                        tasks.byId(saved.getId());
                    }
                });
    }

    public void ownHelper() {
        Order saved = orders.save(new Order());
        runAfterCommit(() -> tasks.byId(saved.getId()));
        runAfterCommit(() -> CompletableFuture.runAsync(() -> tasks.inCaller(saved.getId())));
    }

    private void runAfterCommit(Runnable work) {
        TransactionSynchronizationManager.registerSynchronization(
                new TransactionSynchronization() {
                    @Override
                    public void afterCommit() {
                        work.run();
                    }
                });
    }

    public void whenThereIsNone() {
        Order saved = orders.save(new Order());
        if (TransactionSynchronizationManager.isSynchronizationActive()) {
            runAfterCommit(() -> tasks.byId(saved.getId()));
        } else {
            tasks.byId(saved.getId());
        }
    }

    public void ownExecutor() {
        Order saved = orders.save(new Order());
        afterCommit.execute(() -> tasks.inCaller(saved.getId()));
        CompletableFuture.runAsync(() -> tasks.inCaller(saved.getId()), afterCommit);
    }

    public void delayed() {
        Order saved = orders.save(new Order());
        scheduler.schedule(() -> tasks.inCaller(saved.getId()), Instant.now().plusSeconds(5));
        CompletableFuture.runAsync(
                () -> tasks.inCaller(saved.getId()),
                CompletableFuture.delayedExecutor(5, TimeUnit.SECONDS));
    }

    public void listenerAfterCommit() {
        events.publishEvent(new Events.AfterCommit(orders.save(new Order()).getId()));
    }

    public void listenerWithCondition() {
        events.publishEvent(new Events.Sometimes(orders.save(new Order()).getId(), "small"));
    }

    public void listenerInCaller() {
        events.publishEvent(new Events.InCaller(orders.save(new Order()).getId()));
    }

    public void taskLooksElsewhere() {
        Order saved = orders.save(new Order());
        tasks.onlyMail(saved);
        tasks.customer(saved.getId());
        tasks.customerReference(saved.getId());
        tasks.others(saved.getId());
        tasks.byId(saved.getCustomerId());
        tasks.inCaller(saved.getId());
    }

    public void taskWaits() throws InterruptedException {
        Order saved = orders.save(new Order());
        tasks.slept(saved.getId());
        tasks.polled(saved.getId());
        tasks.retried(saved.getId());
        tasks.requested(saved.getId());
        tasks.uploaded(saved.getId());
        tasks.joined(saved.getId());
        tasks.onFailure(saved.getId());
    }

    public void onThis() {
        later(orders.save(new Order()).getId());
    }

    @Async
    public void later(Long id) {
        orders.findById(id).orElseThrow();
    }

    @Transactional(readOnly = true)
    public void readOnly() {
        tasks.byId(orders.save(new Order()).getId());
    }

    @Transactional(propagation = Propagation.SUPPORTS)
    public void maybeNone() {
        tasks.byId(orders.save(new Order()).getId());
    }

    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public void suspended() {
        tasks.byId(orders.save(new Order()).getId());
    }

    static class NoTransaction {
        private Orders orders;
        private Tasks tasks;
        private TransactionOperations transactions;

        void none() {
            tasks.byId(orders.save(new Order()).getId());
        }

        void afterTemplate() {
            Order order = new Order();
            transactions.executeWithoutResult(status -> orders.save(order));
            tasks.byId(order.getId());
        }
    }
}
