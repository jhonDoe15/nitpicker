package shop;

import java.util.concurrent.locks.ReentrantLock;
import org.redisson.api.RLock;
import org.redisson.api.RedissonClient;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Locks {
    private final Accounts accounts;
    private final RedissonClient redisson;
    private final JdbcTemplate jdbc;
    private final Inner inner;

    public Locks(Accounts accounts, RedissonClient redisson, JdbcTemplate jdbc, Inner inner) {
        this.accounts = accounts;
        this.redisson = redisson;
        this.jdbc = jdbc;
        this.inner = inner;
    }

    private final ReentrantLock lock = new ReentrantLock();

    public synchronized void synchronizedMethod(Long id, int amount) {
        change(id, amount);
    }

    public void synchronizedBlock(Long id, int amount) {
        synchronized (lock) {
            change(id, amount);
        }
    }

    public void javaLock(Long id, int amount) {
        lock.lock();
        try {
            change(id, amount);
        } finally {
            lock.unlock();
        }
    }

    public void distributedLock(Long id, int amount) {
        RLock held = redisson.getLock("account:" + id);
        held.lock();
        try {
            inner.changeUnderTheLockOfTheCaller(id, amount);
        } finally {
            held.unlock();
        }
    }

    @Transactional
    public void advisoryLock(Long id, int amount) {
        jdbc.queryForObject("select pg_advisory_xact_lock(?)", Object.class, id);
        change(id, amount);
    }

    private void change(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
        accounts.save(account);
    }
}
