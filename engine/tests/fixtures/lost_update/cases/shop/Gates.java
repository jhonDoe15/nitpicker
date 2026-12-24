package shop;

import java.time.Duration;
import java.util.concurrent.TimeUnit;
import org.redisson.api.RLock;
import org.redisson.api.RedissonClient;
import org.springframework.data.redis.core.StringRedisTemplate;
import org.springframework.stereotype.Service;

@Service
public class Gates {
    private final Members members;
    private final RedissonClient redisson;
    private final StringRedisTemplate redis;
    private final LockTemplate locks;

    public Gates(Members members, RedissonClient redisson, StringRedisTemplate redis, LockTemplate locks) {
        this.members = members;
        this.redisson = redisson;
        this.redis = redis;
        this.locks = locks;
    }

    @DistributedLock("#id")
    public void annotated(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
        members.save(member);
    }

    public void tried(Long id, int amount) throws InterruptedException {
        RLock lock = redisson.getLock("member:" + id);
        if (!lock.tryLock(3, TimeUnit.SECONDS)) {
            throw new IllegalStateException("Busy");
        }
        try {
            Member member = members.findById(id).orElseThrow();
            member.setPoints(member.getPoints() - amount);
            members.save(member);
        } finally {
            lock.unlock();
        }
    }

    public void keyInRedis(Long id, int amount) {
        if (!Boolean.TRUE.equals(redis.opsForValue().setIfAbsent("lock:" + id, "1", Duration.ofSeconds(3)))) {
            return;
        }
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
        members.save(member);
        redis.delete("lock:" + id);
    }

    public void wrapped(Long id, int amount) {
        locks.withLock("member:" + id, () -> {
            Member member = members.findById(id).orElseThrow();
            member.setPoints(member.getPoints() - amount);
            members.save(member);
        });
    }
}
