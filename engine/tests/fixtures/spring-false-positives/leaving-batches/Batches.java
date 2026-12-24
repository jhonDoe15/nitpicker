package demo;

import java.util.List;

public class Batches {
    private final OrderRepository orders;

    public Batches(OrderRepository orders) {
        this.orders = orders;
    }

    public Order firstStale(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                orders.saveAll(List.of(row));
                return row;
            }
        }
        return null;
    }

    public void dropFirst(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                orders.deleteAll(List.of(row));
                break;
            }
        }
    }

    public void every(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                orders.saveAll(List.of(row)); // reported
                continue;
            }
        }
    }

    public void eachGroup(List<List<Order>> groups) {
        for (List<Order> rows : groups) {
            for (Order row : rows) {
                if (row.stale()) {
                    orders.deleteAll(List.of(row)); // reported
                    break;
                }
            }
        }
    }
}
