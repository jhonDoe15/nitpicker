package g;

import c.Client;

public class Store {
    private Client rest;

    public Object load(String id) {
        return rest.getForObject("/stored/" + id, Object.class);
    }
}
