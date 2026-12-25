package guarded;

import java.util.concurrent.atomic.AtomicBoolean;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionDefinition;
import org.springframework.transaction.support.DefaultTransactionDefinition;
import org.springframework.transaction.support.TransactionTemplate;
import redis.clients.jedis.Jedis;
import redis.clients.jedis.params.SetParams;

@Service
public class Guarded {
    private final Meters meters;
    private final Jedis jedis;
    private final PlatformTransactionManager transactions;
    private final AtomicBoolean busy = new AtomicBoolean();

    public Guarded(Meters meters, Jedis jedis, PlatformTransactionManager transactions) {
        this.meters = meters;
        this.jedis = jedis;
        this.transactions = transactions;
    }

    public void byAFlag(Long id) {
        if (!busy.compareAndSet(false, true)) {
            return;
        }
        add(id);
        busy.set(false);
    }

    public void beforeAFlag(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1; // reported
        meters.save(meter);
        busy.compareAndSet(false, true);
    }

    public void byAKeyInRedis(Long id) {
        if (jedis.set("meter" + id, "1", new SetParams().nx()) != null) {
            add(id);
        }
    }

    public void byAScript(Long id) {
        if (jedis.eval("return redis.call('set', 'meter', 1, 'NX')") != null) {
            add(id);
        }
    }

    public void afterAPlainRead(Long id) {
        jedis.get("meter" + id);
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1; // reported
        meters.save(meter);
    }

    @OneAtATime
    public void byAnAspect(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1;
        meters.save(meter);
    }

    @Logged
    public void withAnAspectThatOnlyLogs(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1; // reported
        meters.save(meter);
    }

    @StrictTwice
    public void byALevelTwoAnnotationsUp(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1;
        meters.save(meter);
    }

    public void byALevelOfADefinition(Long id) {
        DefaultTransactionDefinition strict = new DefaultTransactionDefinition();
        strict.setIsolationLevel(TransactionDefinition.ISOLATION_SERIALIZABLE);
        new TransactionTemplate(transactions, strict).executeWithoutResult(status -> add(id));
    }

    public void byAGivenDefinition(Long id, TransactionDefinition given) {
        new TransactionTemplate(transactions, given).executeWithoutResult(status -> add(id));
    }

    public void withAPlainDefinition(Long id) {
        DefaultTransactionDefinition plain = new DefaultTransactionDefinition();
        new TransactionTemplate(transactions, plain).executeWithoutResult(status -> {
            Meter meter = meters.findById(id).orElseThrow();
            meter.coins += 1; // reported
        });
    }

    private void add(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.coins += 1;
        meters.save(meter);
    }
}
