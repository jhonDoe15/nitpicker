package kiln;

import java.util.List;
import java.util.function.Function;

public class Feeds {
    record Slot(Long shelf, Long id) {
    }

    abstract static class Source<K, V> {
        public abstract V load(K key);
    }

    static <K, V> Function<K, V> adapt(Source<K, V> source) {
        return source::load;
    }

    static final Function<Slot, List<String>> LABELS = adapt(new Source<>() {
        public List<String> load(Slot slot) {
            return List.of(String.valueOf(slot.id()));
        }
    });

    static final Source<Slot, String> NAME = new Source<>() {
        public String load(Slot slot) {
            return String.valueOf(slot.shelf());
        }

        @Override
        public String toString() {
            return "name";
        }
    };

    static final Source<Slot, Integer> SIZE = new Source<Slot, Integer>() {
        public Integer load(Slot slot) {
            return 1;
        }

        public String extra(Slot slot) {
            return "";
        }
    };
}
