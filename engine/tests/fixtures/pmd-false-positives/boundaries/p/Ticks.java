package p;

import org.springframework.kafka.annotation.KafkaListener;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Component;
import org.springframework.web.bind.annotation.GetMapping;

@Component
class Ticks {
    private final org.slf4j.Logger log = org.slf4j.LoggerFactory.getLogger(Ticks.class);

    @Scheduled(fixedDelay = 60_000)
    void tick() {
        try {
            work();
        } catch (Exception e) {
            log.error("tick failed", e);
        }
    }

    @KafkaListener(topics = "orders")
    void onOrder(String order) {
        try {
            work();
        } catch (RuntimeException e) {
            log.warn("order {} failed", order, e);
        }
    }

    @Scheduled(fixedDelay = 60_000)
    void quiet() {
        try {
            work();
        } catch (Exception e) {
            work();
        }
    }

    @GetMapping("/run")
    String run() {
        try {
            work();
        } catch (Exception e) {
            log.error("run failed", e);
        }
        return "ok";
    }

    void plain() {
        try {
            work();
        } catch (Exception e) {
            log.error("failed", e);
        }
    }

    private void work() {
    }
}
