package org.springframework.scheduling;

import java.time.Instant;

public interface TaskScheduler {
    void schedule(Runnable task, Instant at);
}
