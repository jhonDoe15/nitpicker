package lib;

import org.springframework.web.client.RestOperations;

public class RemotePricing implements Pricing {
    private final RestOperations rest;

    public RemotePricing(RestOperations rest) {
        this.rest = rest;
    }

    @Override
    public int price(long id) {
        return rest.getForObject("/price/" + id, Integer.class);
    }

    @Override
    public String label(long id) {
        return rest.getForObject("/label/" + id, String.class);
    }
}
