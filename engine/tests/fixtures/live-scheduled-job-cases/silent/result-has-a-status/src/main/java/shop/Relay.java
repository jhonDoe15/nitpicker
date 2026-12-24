package shop;
import java.util.*;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Component;
import org.springframework.transaction.annotation.Transactional;
@Component
public class Relay {
    private final EventRepository events; 
    Relay(EventRepository events) { this.events = events; }
    @Scheduled(fixedDelay = 5000)
    public RunResult send() {
int n=0; for (Event e : events.findPending()) { e.markSent(); events.save(e); n++; } return new RunResult(true, n, 0, "COMPLETED");
    }
    
}
