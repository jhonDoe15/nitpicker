package cases;

import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.Set;

public final class Traps {
    private final Orders orders;
    private final EntityManager entities;

    public Traps(Orders orders, EntityManager entities) {
        this.orders = orders;
        this.entities = entities;
    }

    public List<String> seeded() {
        List<String> found = new ArrayList<>(List.of("header"));
        for (String order : orders.findAll()) {
            found.add(order);
        }
        return found;
    }

    public List<String> guarded() {
        List<String> found = new ArrayList<>();
        int taken = 0;
        for (String order : orders.findAll()) {
            if (taken++ < 3) {
                found.add(order);
            }
        }
        return found;
    }

    public List<String> guardedEach() {
        List<String> found = new ArrayList<>();
        orders.findAll().forEach(order -> {
            if (found.size() < 3) {
                found.add(order);
            }
        });
        return found;
    }

    public List<String> twoBounds() {
        List<String> all = orders.findAll();
        List<String> found = new ArrayList<>();
        for (int at = 0; at < all.size() && at < 3; at++) {
            found.add(all.get(at));
        }
        return found;
    }

    public List<String> lastThree() {
        List<String> all = orders.findAll();
        List<String> found = new ArrayList<>();
        for (int at = Math.max(0, all.size() - 3); at < all.size(); at++) {
            found.add(all.get(at));
        }
        return found;
    }

    public List<String> subCleared() {
        List<String> found = new ArrayList<>();
        found.addAll(orders.findAll());
        found.subList(3, found.size()).clear();
        return found;
    }

    public List<String> popped() {
        LinkedList<String> found = new LinkedList<>(orders.findAll());
        while (!found.isEmpty()) {
            found.pop();
        }
        return found;
    }

    public List<String> iteratorRemoved() {
        List<String> found = new ArrayList<>(orders.findAll());
        int seen = 0;
        for (Iterator<String> left = found.iterator(); left.hasNext();) {
            left.next();
            if (++seen > 3) {
                left.remove();
            }
        }
        return found;
    }

    public List<String> early(boolean stop) {
        List<String> found = new ArrayList<>();
        if (stop) {
            return found;
        }
        found.addAll(orders.findAll());
        return found;
    }

    public List<?> capSometimes(boolean open) {
        Query query = entities.createQuery("select o from Order o");
        if (!open) {
            query.setMaxResults(3);
        }
        return query.getResultList();
    }

    public List<String> byIdsFixed() {
        return orders.findByIdIn(List.of(1, 2));
    }

    public Set<String> setCopy() {
        return Set.copyOf(orders.findAll().stream().map(order -> order.substring(0, 1)).toList());
    }

    public List<String> widened() {
        return List.of("a").stream().toList();
    }

    public List<String> latest() {
        return orders.findLatest();
    }

    public List<String> continued() {
        List<String> found = new ArrayList<>();
        for (String order : orders.findAll()) {
            if (found.size() >= 3) {
                continue;
            }
            found.add(order);
        }
        return found;
    }

    public List<String> returnedEach() {
        List<String> found = new ArrayList<>();
        orders.findAll().forEach(order -> {
            if (found.size() >= 3) {
                return;
            }
            found.add(order);
        });
        return found;
    }

    public List<String> trimmedResult() {
        List<String> all = orders.findAll();
        if (all.size() > 10) {
            all.subList(10, all.size()).clear();
        }
        return all;
    }

    public List<String> retained() {
        List<String> all = orders.findAll();
        all.retainAll(List.of("row1", "row2"));
        return all;
    }

    public List<String> trimmedByHelper() {
        List<String> all = orders.findAll();
        trim(all);
        return all;
    }

    private void trim(List<String> all) {
        all.removeIf(order -> order.length() > 4);
    }

    public List<String> readAndKept() {
        List<String> all = orders.findAll();
        return all.stream().filter(order -> all.contains(order)).toList();
    }

    public List<String> topLevel() {
        return orders.findAllTopLevelByOwner("a");
    }

    public List<?> cappedLater() {
        Query query = entities.createQuery("select o from Order o");
        List<?> all = query.getResultList();
        query.setMaxResults(1);
        return all;
    }

    public List<String> byFirstName() {
        return orders.findByFirstName("a");
    }
}
