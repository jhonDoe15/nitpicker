package demo;

import java.lang.reflect.Method;
import java.util.List;

public class Lookups {
    public Method firstLookup(List<String> names) throws Exception {
        for (String name : names) {
            if (name.isEmpty()) {
                return String.class.getMethod("trim");
            }
        }
        return null;
    }

    public void everyLookup(List<String> names) throws Exception {
        for (String name : names) {
            use(String.class.getMethod("trim"));
        }
    }

    public boolean firstPattern(List<String> names) {
        for (String name : names) {
            if (name.isEmpty()) {
                return name.matches("a+b");
            }
        }
        return false;
    }

    public void everyPattern(List<String> names) {
        for (String name : names) {
            use(name.matches("a+b"));
        }
    }

    public boolean firstKnown(List<String> names, List<Row> known) {
        for (String name : names) {
            if (name.isEmpty()) {
                return known.stream().anyMatch(row -> row.key().equals(name));
            }
        }
        return false;
    }

    public void everyKnown(List<String> names, List<Row> known) {
        for (String name : names) {
            use(known.stream().anyMatch(row -> row.key().equals(name)));
        }
    }

    interface Row {
        String key();
    }

    private void use(Object value) {
        value.hashCode();
    }
}
