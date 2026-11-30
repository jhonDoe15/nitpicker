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

public final class LeakyWorkers {
    private static final ThreadLocal<String> TENANT = new ThreadLocal<>();

    private LeakyWorkers() {
    }

    static String current() {
        return TENANT.get();
    }

    public static class AuditJob {
        @Scheduled(fixedDelay = 1000)
        public void sweep() {
            TENANT.set("system"); // violation: RequestThreadLocalNotCleared
            MDC.put("job", "sweep");
        }

        @Async("pool")
        public CompletableFuture<Void> notifyLater(String tenant) {
            MDC.put("tenant", tenant);
            return CompletableFuture.completedFuture(null);
        }
    }

    public static class TenantTask implements Runnable {
        @Override
        public void run() {
            TENANT.set("acme");
        }
    }

    public static class TenantQuery implements Callable<String> {
        @Override
        public String call() {
            TENANT.set("query");
            return "done";
        }
    }

    public static class TenantInterceptor implements HandlerInterceptor {
        @Override
        public boolean preHandle(HttpServletRequest request, Object response, Object handler) {
            TENANT.set(request.getHeader("X-Tenant"));
            return true;
        }
    }

    public static class OrderListener implements MessageListener {
        @Override
        public void onMessage(Message message) {
            MDC.put("order", "next");
        }

        @KafkaListener(topics = "orders")
        public void onOrder(String payload) {
            TENANT.set(payload);
        }
    }
}
