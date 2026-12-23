package shop;

import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.scheduling.annotation.Schedules;

class Jobs {
    @Scheduled(fixedRate = 60_000)
    void sweep() {}

    @Async("jobs")
    @Scheduled(fixedRate = 60_000) // reported
    void fanOut() {}
}

class Grouped {
    @Async("jobs")
    @Schedules({
        @Scheduled(fixedRate = 1000), // reported
        @Scheduled(fixedRate = 2000), // reported
    })
    void both() {}
}

@Async
class Background {
    @Scheduled(fixedRateString = "PT1M") // reported
    void refresh() {}
}
