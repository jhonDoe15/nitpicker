package shop;

import com.cloudinary.Uploader;
import jakarta.persistence.EntityManager;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import org.springframework.retry.annotation.Retryable;
import org.springframework.scheduling.annotation.Async;
import org.springframework.web.client.RestTemplate;

public class Tasks {
    private Orders orders;
    private Jobs jobs;
    private Customers customers;
    private EntityManager manager;
    private Mail mail;
    private Images images;
    private RestTemplate rest;

    @Async
    public void byId(Long id) {
        orders.findById(id).orElseThrow();
    }

    @Async
    public void byRow(Order order) {
        orders.findById(order.getId()).orElseThrow();
    }

    @Async
    public void byText(String id) {
        load(Long.parseLong(id));
    }

    private Order load(long id) {
        return orders.findById(id).orElseThrow();
    }

    @Async
    public void exists(Long id) {
        if (orders.existsById(id)) {
            mail.send("new order");
        }
    }

    @Async
    public void ofCustomer(Long id, Long customerId) {
        orders.findByIdAndCustomerId(id, customerId).orElseThrow();
    }

    @Async
    public void customersOwn(Long customerId, Long id) {
        orders.findByCustomerIdAndId(customerId, id).orElseThrow();
    }

    @Async
    public void reference(Long id) {
        manager.getReference(Order.class, id);
    }

    @Async
    public void job(String jobId) {
        jobs.findByJobId(jobId).orElseThrow();
    }

    @Async
    public void onlyMail(Order order) {
        mail.send("order " + order.getId());
    }

    @Async
    public void customer(Long id) {
        customers.findById(id).orElseThrow();
    }

    @Async
    public void customerReference(Long id) {
        manager.getReference(Customer.class, id);
    }

    @Async
    public void others(Long id) {
        orders.findByIdNot(id);
        orders.findByCustomerId(id);
    }

    @Async
    public void slept(Long id) throws InterruptedException {
        Thread.sleep(500);
        orders.findById(id).orElseThrow();
    }

    @Async
    public void polled(Long id) throws InterruptedException {
        for (int attempt = 0; attempt < 5; attempt++) {
            Optional<Order> found = orders.findById(id);
            if (found.isPresent()) {
                return;
            }
            Thread.sleep(100);
        }
    }

    @Async
    public void requested(Long id) {
        String note = rest.getForObject("/notes/" + id, String.class);
        orders.findById(id).ifPresent(order -> order.setNote(note));
    }

    @Async
    public void requestedLater(Long id) {
        Order order = orders.findById(id).orElseThrow();
        order.setNote(rest.getForObject("/notes/" + id, String.class));
    }

    @Async
    public void uploaded(Long id) {
        String address = images.store(new byte[0]);
        orders.findById(id).ifPresent(order -> order.setNote(address));
    }

    @Async
    public void joined(Long id) {
        CompletableFuture.runAsync(() -> mail.send("new order")).join();
        orders.findById(id).orElseThrow();
    }

    @Async
    @Retryable
    public void retried(Long id) {
        orders.findById(id).orElseThrow();
    }

    @Async
    public void onFailure(Long id) {
        try {
            mail.send("new order");
        } catch (RuntimeException failure) {
            orders.findById(id).ifPresent(order -> order.setNote("failed"));
        }
    }

    public void inCaller(Long id) {
        orders.findById(id).orElseThrow();
    }

    interface Images {
        String store(byte[] file);
    }

    static class CloudImages implements Images {
        private Uploader uploader;

        @Override
        public String store(byte[] file) {
            return uploader.upload(file);
        }
    }

    interface Mail {
        void send(String text);
    }
}
