package org.springframework.core.task;

public interface AsyncTaskExecutor extends java.util.concurrent.Executor {
    java.util.concurrent.Future<?> submit(Runnable task);
}
