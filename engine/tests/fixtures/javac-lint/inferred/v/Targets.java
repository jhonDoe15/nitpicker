package v;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class Targets {
    Map<String, List<Item>> grouped(Stream<Item> items) {
        return items.collect(Collectors.groupingBy(item -> item.old()));
    }

    Map<String, Item> keyed(List<Item> items) {
        return items.stream().collect(Collectors.toMap(item -> item.old(), Function.identity()));
    }

    Map<Integer, Integer> lengths(Stream<Item> items) {
        return items.collect(Collectors.toMap(Item::hashCode, item -> Integer.valueOf(item.old().length())));
    }

    void sorted(List<Item> items) {
        items.sort(Comparator.comparing(item -> item.old()));
    }

    List<Item> copied(Map<String, Item> map) {
        return new ArrayList<>(map.values().stream().filter(item -> item.old().isEmpty()).collect(Collectors.toList()));
    }
}
