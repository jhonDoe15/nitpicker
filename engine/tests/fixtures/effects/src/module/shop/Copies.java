package shop;

import java.util.ArrayList;
import java.util.List;

public class Copies {
    public List<String> grown(List<String> names) {
        List<String> all = new ArrayList<>();
        for (String name : names) {
            List<String> next = new ArrayList<>(all);
            next.add(name);
            all = next;
        }
        return all;
    }

    public List<String> appended(List<String> names) {
        List<String> all = new ArrayList<>();
        for (String name : names) {
            all.add(name);
        }
        return all;
    }

    public List<String> sometimes(List<String> names) {
        List<String> all = new ArrayList<>();
        for (String name : names) {
            if (name.isEmpty()) {
                all = new ArrayList<>(all);
            }
            all.add(name);
        }
        return all;
    }

    public List<String> reduced(List<String> names) {
        return names.stream().reduce(new ArrayList<String>(), (sum, name) -> {
            List<String> next = new ArrayList<>(sum);
            next.add(name);
            return (ArrayList<String>) next;
        }, (first, second) -> first);
    }
}
