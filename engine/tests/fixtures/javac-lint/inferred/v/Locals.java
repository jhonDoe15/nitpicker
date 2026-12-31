package v;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

class Locals {
    void casts(List<Item> items, String name) {
        var names = List.of(name);
        var counts = new HashMap<String, Integer>();
        var copy = new ArrayList<>(items);
        var byName = items.stream().collect(Collectors.toMap(Item::old, item -> item));
        String one = (String) names.get(0);
        Item two = (Item) copy.get(0);
        Item three = (Item) byName.get(name);
        Object four = (Object) Map.of(name, counts).get(name);
        List raw = copy;
    }
}

class Iterated {
    void casts(String name) throws Exception {
        for (var each : List.of(name)) {
            Object one = (String) each;
        }
        try (var reader = Iterated.open(name)) {
            Object two = (java.io.StringReader) reader;
        }
    }

    static <T> java.io.StringReader open(T value) {
        return null;
    }

    static <T extends AutoCloseable> T same(T value) {
        return value;
    }
}
