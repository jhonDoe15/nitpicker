package org.springframework.core.task;

public class SyncTaskExecutor implements java.util.concurrent.Executor {
    @Override
    public void execute(Runnable task) {
        task.run();
    }
}
