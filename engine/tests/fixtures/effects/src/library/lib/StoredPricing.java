package lib;

import org.springframework.web.client.RestOperations;

public class StoredPricing implements Pricing {
    private final RestOperations rest;
    private final OrderRepository orders;

    public StoredPricing(RestOperations rest, OrderRepository orders) {
        this.rest = rest;
        this.orders = orders;
    }

    @Override
    public int price(long id) {
        orders.findById(id);
        return rest.getForObject("/stored/" + id, Integer.class);
    }

    @Override
    public String label(long id) {
        return "order " + id;
    }
}
