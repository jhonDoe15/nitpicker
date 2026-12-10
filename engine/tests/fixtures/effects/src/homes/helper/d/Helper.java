package d;

import c.Client;
import g.Store;

public class Helper {
    private Client rest;
    private Store store = new Store();

    public Object fetch(String id) {
        return rest.getForObject("/items/" + id, Object.class);
    }

    public Object stored(String id) {
        return store.load(id);
    }

    public int size(String id) {
        return id.length();
    }
}
