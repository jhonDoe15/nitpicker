package demo;

import java.util.List;

public class Orders {
    private final OrderRepository orders;

    public Orders(OrderRepository orders) {
        this.orders = orders;
    }

    public Order firstStale(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                return orders.save(row);
            }
        }
        return null;
    }

    public void dropFirst(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                orders.delete(row);
                break;
            }
        }
    }

    public void every(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                orders.save(row); // reported
                continue;
            }
        }
    }

    public void eachGroup(List<List<Order>> groups) {
        for (List<Order> rows : groups) {
            for (Order row : rows) {
                if (row.stale()) {
                    orders.delete(row); // reported
                    break;
                }
            }
        }
    }
}
