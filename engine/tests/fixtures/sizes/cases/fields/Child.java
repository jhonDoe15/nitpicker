package cases.fields;

import java.util.List;

final class Child extends Base {
    private List<String> items;

    @Override
    List<String> peek() {
        return items;
    }

    @Override
    void set(List<String> wanted) {
        items = wanted;
    }
}

abstract class Base {
    abstract List<String> peek();

    abstract void set(List<String> wanted);

    void trim() {
        peek().clear();
    }

    void reset() {
        set(List.of("a"));
    }
}
