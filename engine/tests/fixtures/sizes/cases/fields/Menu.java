package cases.fields;

import java.util.List;

final class Menu {
    private final List<String> items;

    Menu(List<String> first) {
        items = first;
    }

    void add(List<String> more) {
        items.addAll(more);
    }

    List<String> items() {
        return items;
    }
}
