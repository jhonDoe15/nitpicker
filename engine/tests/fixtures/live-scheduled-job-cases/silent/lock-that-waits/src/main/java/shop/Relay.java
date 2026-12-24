package shop;
import java.util.*;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Component;
import org.springframework.transaction.annotation.Transactional;
@Component
public class Relay {
    private final EventRepository events; private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
    Relay(EventRepository events) { this.events = events; }
    @Scheduled(fixedDelay = 5000)
    public void send() {
if (!lock.tryLock(30, java.util.concurrent.TimeUnit.SECONDS)) return; try { for (Event e : events.findPending()) { e.markSent(); events.save(e);} } finally { lock.unlock(); }
    }
    
}
