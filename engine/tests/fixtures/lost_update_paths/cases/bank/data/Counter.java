package bank;

import java.util.concurrent.locks.ReentrantLock;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class Counter {
    private final Payments payments;
    private final ReentrantLock gate = new ReentrantLock();

    public Counter(Payments payments) {
        this.payments = payments;
    }

    @PostMapping
    public void pay(Long id, int amount) {
        payments.pay(id, amount);
    }

    @PostMapping
    public void payStrictly(Long id, int amount) {
        payments.payStrictly(id, amount);
    }

    @PostMapping
    public void payUnderALock(Long id, int amount) {
        gate.lock();
        try {
            payments.payUnderALock(id, amount);
        } finally {
            gate.unlock();
        }
    }
}
