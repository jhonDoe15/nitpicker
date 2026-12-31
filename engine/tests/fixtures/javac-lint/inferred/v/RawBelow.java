package v;

import java.util.List;

class RawBelow {
    static class Window<K> {}

    static class Policy<K> {}

    static class Table<K> {
        void suppress(Policy<? super K> policy) {}

        void reduce(Policy<? extends K> policy) {}
    }

    static Policy<Window> raw() {
        return null;
    }

    void takes(Table<Window<String>> table) {
        table.suppress(raw());
    }

    void needs(Table<List<String>> table, List<List> raws) {
        table.suppress(null);
        Policy<List> policy = new Policy<>();
        table.suppress(policy);
    }
}
