package shop;

import org.springframework.scheduling.annotation.Scheduled;

class Jobs {
    @Scheduled(fixedRate = 60_000) // reported
    void sweep() {}

    @Scheduled(fixedDelay = 60_000)
    void poll() {}
}
