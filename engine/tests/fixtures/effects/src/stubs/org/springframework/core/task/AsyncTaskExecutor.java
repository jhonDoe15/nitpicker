package org.springframework.core.task;

public interface AsyncTaskExecutor extends TaskExecutor {
    java.util.concurrent.Future<?> submit(Runnable task);
}
