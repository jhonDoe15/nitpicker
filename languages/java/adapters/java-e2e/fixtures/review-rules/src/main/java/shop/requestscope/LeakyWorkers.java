package shop.requestscope;

import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import org.slf4j.MDC;
import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;

public final class LeakyWorkers {
    private static final ThreadLocal<String> TENANT = new ThreadLocal<>(); // violation: ThreadLocalNeverRemoved

    private LeakyWorkers() {
    }

    static String current() {
        return TENANT.get();
    }

    public static class AuditJob {
        @Scheduled(fixedDelay = 1000)
        public void sweep() {
            TENANT.set("system"); // violation: RequestThreadLocalNotCleared
            MDC.put("job", "sweep"); // violation: RequestThreadLocalNotCleared
        }

        @Async("pool")
        public CompletableFuture<Void> notifyLater(String tenant) {
            MDC.put("tenant", tenant); // violation: RequestThreadLocalNotCleared
            return CompletableFuture.completedFuture(null);
        }
    }

    public static class TenantTask implements Runnable {
        @Override
        public void run() {
            TENANT.set("acme"); // violation: RequestThreadLocalNotCleared
        }
    }

    public static class TenantQuery implements Callable<String> {
        @Override
        public String call() {
            TENANT.set("query"); // violation: RequestThreadLocalNotCleared
            return "done";
        }
    }
}
