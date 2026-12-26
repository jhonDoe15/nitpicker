package shop;
import java.util.*;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Component;
import org.springframework.transaction.annotation.Transactional;
@Component
public class Relay {
    private final EventRepository events; @org.springframework.beans.factory.annotation.Autowired StatRepository stats;
    Relay(EventRepository events) { this.events = events; }
    @Scheduled(fixedDelay = 5000)
    public int send() {
List<Event> l = events.findByActiveTrue(); stats.save(new Stat(l.size())); return l.size();
    }
    
}
