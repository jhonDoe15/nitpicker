package events;

import org.springframework.context.event.EventListener;
import org.springframework.scheduling.annotation.Async;
import org.springframework.security.LoginFailed;
import org.springframework.stereotype.Component;

@Component
public class Listeners {
    private final Meters meters;

    public Listeners(Meters meters) {
        this.meters = meters;
    }

    @EventListener
    public void insideThePublisher(Paid paid) {
        Meter meter = meters.findById(paid.meter()).orElseThrow();
        meter.paid += 1;
        meters.save(meter);
    }

    @EventListener
    public void ofTheLibrary(LoginFailed failed) {
        Meter meter = meters.findById(failed.account()).orElseThrow();
        meter.logins += 1; // reported
        meters.save(meter);
    }

    @Async
    @EventListener
    public void onItsOwnThread(Paid paid) {
        Meter meter = meters.findById(paid.meter()).orElseThrow();
        meter.mails += 1; // reported
        meters.save(meter);
    }
}

record Paid(Long meter) {}
