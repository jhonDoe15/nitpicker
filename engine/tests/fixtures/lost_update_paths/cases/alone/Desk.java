package alone;

import java.util.concurrent.locks.ReentrantLock;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Service;

@Service
public class Desk {
    private final Meters meters;
    private final ReentrantLock lock = new ReentrantLock();

    public Desk(Meters meters) {
        this.meters = meters;
    }

    public void clear(Long id) {
        lock.lock();
        Meter meter = meters.findById(id).orElseThrow();
        meter.behindALock = 0;
        meters.save(meter);
        lock.unlock();
    }

    @Scheduled
    public void count(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.behindALock += 1; // reported
        meters.save(meter);
    }
}
