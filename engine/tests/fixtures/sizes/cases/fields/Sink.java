package cases.fields;

import java.util.ArrayList;
import java.util.List;

final class Sink {
    private Sink() {
    }

    static List<String> empty() {
        return new ArrayList<>();
    }

    static void drain(List<String> names) {
        names.subList(Math.min(1, names.size()), names.size()).clear();
    }
}
