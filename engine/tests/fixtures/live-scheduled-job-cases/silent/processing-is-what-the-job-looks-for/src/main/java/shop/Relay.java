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
    public void send() {
for (Event e : events.findByStatus("PROCESSING")) { e.setStatus("COMPLETED"); events.save(e); }
    }
    
}
