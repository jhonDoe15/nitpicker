package alone;

import com.xxl.job.core.handler.annotation.XxlJob;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.util.TimerTask;
import org.quartz.Job;
import org.springframework.amqp.rabbit.annotation.RabbitHandler;
import org.springframework.amqp.rabbit.annotation.RabbitListener;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.scheduling.annotation.Schedules;
import org.springframework.stereotype.Component;

@Component
public class Jobs {
    private final Meters meters;

    public Jobs(Meters meters) {
        this.meters = meters;
    }

    @Schedules({@Scheduled, @Scheduled})
    public void twice(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.twice += 1;
        meters.save(meter);
    }

    @Nightly
    public void own(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.own += 1;
        meters.save(meter);
    }

    @XxlJob("count")
    public void xxl(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.xxl += 1;
        meters.save(meter);
    }
}

@Scheduled
@Retention(RetentionPolicy.RUNTIME)
@interface Nightly {}

@Component
@RabbitListener
class Letters {
    private final Meters meters;

    Letters(Meters meters) {
        this.meters = meters;
    }

    @RabbitHandler
    public void onLetter(Long id) {
        Meter meter = meters.findById(id).orElseThrow();
        meter.classListener += 1;
        meter.shared += 1; // reported
        meters.save(meter);
    }
}

class Count implements Job {
    private Meters meters;

    @Override
    public void execute(Object context) {
        Meter meter = meters.findById(1L).orElseThrow();
        meter.quartz += 1;
        meter.shared += 1; // reported
        meters.save(meter);
    }
}

class Tick extends TimerTask {
    private Meters meters;

    @Override
    public void run() {
        Meter meter = meters.findById(1L).orElseThrow();
        meter.timer += 1;
        meters.save(meter);
    }
}

class Worker implements Runnable {
    private Meters meters;

    @Override
    public void run() {
        Meter meter = meters.findById(1L).orElseThrow();
        meter.worker += 1;
        meters.save(meter);
    }
}
