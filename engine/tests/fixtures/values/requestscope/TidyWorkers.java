package values.requestscope;

import jakarta.jms.Message;
import jakarta.jms.MessageListener;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import javax.servlet.http.HttpServletRequest;
import org.slf4j.MDC;
import org.springframework.kafka.annotation.KafkaListener;
import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.web.servlet.HandlerInterceptor;

public final class TidyWorkers {
    private static final ThreadLocal<String> TENANT = new ThreadLocal<>();

    private TidyWorkers() {
    }

    static String current() {
        return TENANT.get();
    }

    public static class AuditJob {
        @Scheduled(fixedDelay = 1000)
        public void sweep() {
            TENANT.set("system");
            try {
                MDC.put("job", "sweep");
            } finally {
                TENANT.remove();
                MDC.remove("job");
            }
        }

        @Async("pool")
        public CompletableFuture<Void> notifyLater(String tenant) {
            try (MDC.MDCCloseable ignored = MDC.putCloseable("tenant", tenant)) {
                TENANT.set(tenant);
            } finally {
                TENANT.remove();
            }
            return CompletableFuture.completedFuture(null);
        }

        // Not a pooled-thread entry point: nothing marks this method as a task.
        public void remember(String tenant) {
            TENANT.set(tenant);
        }
    }

    public static class TenantTask implements Runnable {
        @Override
        public void run() {
            String previous = TENANT.get();
            TENANT.set("acme");
            try {
                MDC.put("task", "tenant");
            } finally {
                TENANT.set(previous);
                MDC.clear();
            }
        }
    }

    /** A thread of its own dies with its values, so nothing is reused. */
    public static class DedicatedThread extends Thread {
        @Override
        public void run() {
            TENANT.set("worker");
        }
    }

    public static class TenantQuery implements Callable<String> {
        @Override
        public String call() {
            try {
                TENANT.set("acme");
                return "done";
            } finally {
                TENANT.remove();
            }
        }
    }

    public static class TenantInterceptor implements HandlerInterceptor {
        @Override
        public boolean preHandle(HttpServletRequest request, Object response, Object handler) {
            TENANT.set(request.getHeader("X-Tenant"));
            return true;
        }

        public void afterCompletion(HttpServletRequest request, Object response, Object handler) {
            TENANT.remove();
        }
    }

    public static class OrderListener implements MessageListener {
        @Override
        public void onMessage(Message message) {
            try (MDC.MDCCloseable ignored = MDC.putCloseable("order", "next")) {
                TENANT.get();
            }
        }

        @KafkaListener(topics = "orders")
        public void onOrder(String payload) {
            TENANT.set(payload);
            TENANT.set(null);
        }

        @Async("pool")
        @Scheduled(fixedDelay = 5000)
        public CompletableFuture<Void> sweepOrders() {
            return CompletableFuture.completedFuture(null);
        }
    }
}
