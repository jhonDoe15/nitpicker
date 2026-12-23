package shop;

import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;

class Jobs {
    @Scheduled(fixedRate = 60_000)
    void sweep() {}

    @Async("jobs")
    @Scheduled(fixedRate = 60_000) // reported
    void fanOut() {}
}

@Async
class Background {
    @Scheduled(fixedRateString = "PT1M") // reported
    void refresh() {}
}
