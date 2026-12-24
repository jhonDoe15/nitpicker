package n;

import java.util.List;

class WrittenCasts {
    static <T extends List> T load() {
        return null;
    }

    static <T> T id(T value) {
        return value;
    }

    void redundant() {
        Object given = (List) WrittenCasts.<List>id(load());
        Object inner = (List) id(WrittenCasts.<List>load());
    }
}
