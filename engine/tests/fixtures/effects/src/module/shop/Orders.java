package shop;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.function.Consumer;
import lib.Lookup;
import lib.Order;
import lib.OrderRepository;
import lib.Pricing;
import org.springframework.kafka.core.KafkaOperations;
import org.springframework.web.client.RestOperations;

public class Orders {
    private static final Map<String, List<Order>> CACHE = new ConcurrentHashMap<>();
    private static List<Order> everything;
    private final OrderRepository orders;
    private final RestOperations rest;
    private final KafkaOperations<String, String> kafka;
    private final Lookup lookup;
    private final Pricing pricing;
    private final PriceClient client;
    private final Mailer mailer;
    private final ExecutorService executor;

    public Orders(OrderRepository orders, RestOperations rest, KafkaOperations<String, String> kafka, Lookup lookup,
            Pricing pricing, PriceClient client, Mailer mailer, ExecutorService executor) {
        this.orders = orders;
        this.rest = rest;
        this.kafka = kafka;
        this.lookup = lookup;
        this.pricing = pricing;
        this.client = client;
        this.mailer = mailer;
        this.executor = executor;
    }

    public List<Order> loadEach(List<Long> ids) {
        List<Order> found = new ArrayList<>();
        for (Long id : ids) {
            found.add(orders.findById(id));
        }
        return found;
    }

    public void throughHelpers(List<Long> ids) {
        for (long id : ids) {
            lookup.load(id);
            pricing.price(id);
            pricing.label(id);
            client.price(id);
            client.cached(id);
            mailer.notifyLater(id);
            mailer.notifyNow(id);
        }
    }

    public void inLambdas(List<Long> ids) {
        ids.forEach(id -> orders.findById(id));
        ids.forEach(orders::findById);
        ids.forEach(new Consumer<Long>() {
            @Override
            public void accept(Long id) {
                rest.getForObject("/order/" + id, Order.class);
            }
        });
        ids.parallelStream().forEach(id -> rest.getForObject("/order/" + id, Order.class));
        ids.parallelStream().forEach(id -> orders.findById(id));
    }

    public void batched(List<List<Order>> chunks, List<Order> all) {
        for (List<Order> chunk : chunks) {
            orders.saveAll(chunk);
        }
        List<Order> pending = new ArrayList<>();
        for (Order order : all) {
            pending.add(order);
            if (pending.size() % 50 == 0) {
                orders.saveAll(pending);
            }
            kafka.send("orders", order.name);
        }
    }

    public int paged() {
        int offset = 0;
        List<Order> page;
        do {
            page = orders.findPage(offset);
            offset += page.size();
        } while (!page.isEmpty());
        return offset;
    }

    public Order retried(long id) {
        RuntimeException last = null;
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                return rest.getForObject("/order/" + id, Order.class);
            } catch (RuntimeException failure) {
                last = failure;
            }
        }
        throw last;
    }

    public void later(List<Long> ids) {
        for (Long id : ids) {
            executor.submit(() -> orders.findById(id));
        }
    }

    public List<Order> remembered(List<String> names) {
        List<Order> found = new ArrayList<>();
        for (String name : names) {
            if (everything == null) {
                everything = orders.findAll();
            }
            found.addAll(CACHE.computeIfAbsent("all", key -> orders.findAll()));
            found.addAll(CACHE.computeIfAbsent(name, key -> orders.findAll()));
        }
        return found;
    }
}
