package demo;

import java.util.List;

public class Helpers {
    private final OrderRepository orders;

    public Helpers(OrderRepository orders) {
        this.orders = orders;
    }

    private void store(Order row) {
        orders.save(row);
    }

    public void firstStale(List<Order> rows) {
        for (Order row : rows) {
            if (row.stale()) {
                store(row);
                return;
            }
        }
    }

    public void every(List<Order> rows) {
        for (Order row : rows) {
            store(row); // reported
        }
    }
}
