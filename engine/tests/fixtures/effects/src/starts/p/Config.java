package p;

import java.util.concurrent.Executor;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Profile;
import org.springframework.core.task.SyncTaskExecutor;
import org.springframework.core.task.TaskExecutor;
import org.springframework.scheduling.concurrent.ThreadPoolTaskExecutor;

public class Config {
    @Bean
    public ExecutorService imports() {
        return Executors.newFixedThreadPool(4);
    }

    @Bean(name = "reports")
    public Executor reportPool() {
        ThreadPoolTaskExecutor pool = new ThreadPoolTaskExecutor();
        pool.setCorePoolSize(2);
        pool.setMaxPoolSize(8);
        pool.setQueueCapacity(500);
        return pool;
    }

    @Bean
    public Executor handoff() {
        ThreadPoolTaskExecutor pool = new ThreadPoolTaskExecutor();
        pool.setQueueCapacity(0);
        return pool;
    }

    @Bean
    public Executor taskExecutor() {
        return Executors.newFixedThreadPool(6);
    }

    @Bean
    public TaskExecutor inCaller() {
        return new SyncTaskExecutor();
    }

    @Bean
    @Profile("test")
    public TaskExecutor profiled() {
        return new SyncTaskExecutor();
    }
}
