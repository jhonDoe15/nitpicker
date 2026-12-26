package org.springframework.core.task;

public class SyncTaskExecutor implements TaskExecutor {
    @Override
    public void execute(Runnable task) {
        task.run();
    }
}
