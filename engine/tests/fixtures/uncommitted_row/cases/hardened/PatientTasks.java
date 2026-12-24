package shop;

import java.util.Optional;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import org.awaitility.core.ConditionFactory;
import org.springframework.retry.RetryOperations;
import org.springframework.retry.annotation.Retryable;
import org.springframework.scheduling.annotation.Async;

/** Work that waits for the row, looks again, or goes on without it. */
public class PatientTasks {
    private Orders orders;
    private RetryOperations retries;
    private ConditionFactory await;
    private BlockingQueue<String> turns;
    private Semaphore permits;

    @Async
    public void template(Long id) {
        retries.execute(context -> orders.findById(id).orElseThrow());
    }

    @Async
    public void awaited(Long id) {
        await.until(() -> orders.existsById(id));
    }

    @Async
    public void helperPauses(Long id) {
        for (int attempt = 0; attempt < 5; attempt++) {
            if (orders.findById(id).isPresent()) {
                return;
            }
            pause();
        }
    }

    @Async
    public void spins(Long id) {
        while (!orders.existsById(id)) {
            Thread.onSpinWait();
        }
    }

    @Async
    public void looksTwice(Long id) {
        Optional<Order> found = orders.findById(id);
        if (found.isEmpty()) {
            pause();
            found = orders.findById(id);
        }
        found.orElseThrow();
    }

    @Async
    public void startsOver(Long id, int left) {
        if (orders.findById(id).isEmpty() && left > 0) {
            pause();
            startsOver(id, left - 1);
        }
    }

    @Async
    public void later(Long id) {
        if (!orders.existsById(id)) {
            CompletableFuture.runAsync(() -> process(id), CompletableFuture.delayedExecutor(1, TimeUnit.SECONDS));
        }
    }

    @Async
    public void keepsItsOwn(Order order) {
        process(orders.findById(order.getId()).orElse(order).getCustomerId());
    }

    @Async
    public void waitsForATurn(Long id) throws InterruptedException {
        turns.take();
        orders.findById(id).orElseThrow();
    }

    @Async
    public void waitsForAPermit(Long id) throws InterruptedException {
        permits.acquire();
        orders.findById(id).orElseThrow();
    }

    private void process(Long id) {}

    private void pause() {
        try {
            Thread.sleep(200);
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
        }
    }
}

@Retryable
class RetriedTasks {
    private Orders orders;

    @Async
    public void onTheClass(Long id) {
        orders.findById(id).orElseThrow();
    }
}

interface Declared {
    @Retryable
    void onTheInterface(Long id);
}

class DeclaredTasks implements Declared {
    private Orders orders;

    @Async
    @Override
    public void onTheInterface(Long id) {
        orders.findById(id).orElseThrow();
    }
}

class QueryTasks {
    private QueriedOrders orders;

    @Async
    public void withLines(Long id) {
        orders.withLines(id).orElseThrow();
    }

    @Async
    public void others(Long id) {
        orders.findChildById(id);
        orders.findOfCustomerById(id);
        orders.findByIdIsNot(id);
    }
}
