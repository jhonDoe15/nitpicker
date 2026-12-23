package org.springframework.scheduling.concurrent;

import org.springframework.core.task.AsyncTaskExecutor;

public class ThreadPoolTaskExecutor implements AsyncTaskExecutor {
    public void setCorePoolSize(int size) {}

    public void setMaxPoolSize(int size) {}

    public void setQueueCapacity(int capacity) {}

    @Override
    public void execute(Runnable task) {}

    @Override
    public java.util.concurrent.Future<?> submit(Runnable task) {
        return null;
    }
}
