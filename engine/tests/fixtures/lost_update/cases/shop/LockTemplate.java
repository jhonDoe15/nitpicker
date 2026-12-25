package shop;

import java.util.concurrent.locks.Lock;
import org.redisson.api.RedissonClient;
import org.springframework.stereotype.Component;

@Component
public class LockTemplate {
    private final RedissonClient redisson;

    public LockTemplate(RedissonClient redisson) {
        this.redisson = redisson;
    }

    public void withLock(String name, Runnable work) {
        Lock lock = redisson.getLock(name);
        lock.lock();
        try {
            work.run();
        } finally {
            lock.unlock();
        }
    }
}
