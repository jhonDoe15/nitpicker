package cases;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.springframework.data.domain.Pageable;

public final class LookAlikes {
    enum Kind { SHORT, LONG }

    private final Orders orders;

    public LookAlikes(Orders orders) {
        this.orders = orders;
    }

    public List<String> page(Pageable page) {
        return orders.findByOwner("a", page);
    }

    public Map<Kind, String> byKind() {
        Map<Kind, String> found = new EnumMap<>(Kind.class);
        for (String order : orders.findAll()) {
            found.put(order.length() > 2 ? Kind.LONG : Kind.SHORT, order);
        }
        return found;
    }

    public Map<Integer, List<String>> grouped() {
        return orders.findAll().stream().collect(Collectors.groupingBy(order -> order.length() % 2));
    }

    public List<Integer> distinct() {
        return orders.findAll().stream().map(String::length).map(length -> length % 2).distinct().toList();
    }

    public List<String> firstTen() {
        List<String> found = new ArrayList<>();
        for (String order : orders.findAll()) {
            found.add(order);
            if (found.size() == 10) {
                break;
            }
        }
        return found;
    }

    public List<String> counted() {
        List<String> found = new ArrayList<>();
        int taken = 0;
        for (String order : orders.findAll()) {
            found.add(order);
            if (++taken == 10) {
                break;
            }
        }
        return found;
    }

    public List<String> batched() {
        List<String> batch = new ArrayList<>();
        for (String order : orders.findAll()) {
            batch.add(order);
            if (batch.size() == 10) {
                batch.clear();
            }
        }
        return batch;
    }

    public List<String> flushed() {
        List<String> batch = new ArrayList<>();
        for (String order : orders.findAll()) {
            batch.add(order);
            flush(batch);
        }
        return batch;
    }

    private void flush(List<String> batch) {
        if (batch.size() > 3) {
            batch.clear();
        }
    }

    public List<String> either(boolean all) {
        return all ? orders.findAll() : List.of("a");
    }

    public List<String> reassigned(List<String> given) {
        if (given.isEmpty()) {
            given = orders.findAll();
        }
        return given;
    }

    public List<String> viaArray() {
        return Arrays.asList(names());
    }

    private String[] names() {
        return orders.findAll().toArray(new String[0]);
    }
}
