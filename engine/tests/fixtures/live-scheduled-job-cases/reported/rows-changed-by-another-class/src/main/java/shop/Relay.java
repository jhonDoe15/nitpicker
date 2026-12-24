package shop;

import java.util.concurrent.atomic.AtomicBoolean;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Component;

@Component
public class Relay {
    private final AtomicBoolean busy = new AtomicBoolean();
    private final EventRepository events;
    @org.springframework.beans.factory.annotation.Autowired
    private Sender sender;
    @Value("${relay.enabled:true}")
    private boolean enabled;

    Relay(EventRepository events) {
        this.events = events;
    }

    @Scheduled(fixedDelayString = "${relay.delay-ms}")
    public int send() {
        int sent = 0;
        for (Event event : events.findPending()) {
            sender.send(event);
            sent++;
        }
        return sent;
    }

    @Scheduled(fixedDelay = 5000)
    public void sendAlone() {
        if (!busy.compareAndSet(false, true)) {
            return;
        }
        send();
        busy.set(false);
    }

    @Scheduled(fixedDelay = 5000)
    public void sendWhenEnabled() {
        if (enabled) {
            sendAlone();
        }
    }

    @Scheduled(fixedDelayString = "${relay.off-in-tests-ms:1000}")
    public int sendLate() {
        return send();
    }

    @Scheduled(cron = "0 0 3 * * *")
    public int sendAtNight() {
        return send();
    }

    @Scheduled(fixedDelay = 5000)
    public int count() {
        return events.findPending().size();
    }
}
