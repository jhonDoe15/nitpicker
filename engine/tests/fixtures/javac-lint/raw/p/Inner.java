package p;

import java.util.List;

public class Inner<E> {
    class Item {
        E value;
    }

    static class Leaf {}

    static class Holder<X> {
        class Deep {}
    }

    Item item;
    Inner.Item qualified;
    Inner<String>.Item typed;
    Leaf leaf;
    Inner.Leaf leafQualified;
    Holder.Deep deep;
    Holder<String>.Deep deepTyped;
    List<Item> items;

    static void use(Inner raw, Inner<String> plain) {
        Inner.Item viaRaw = raw.item;
        Inner<String>.Item viaPlain = plain.item;
        Leaf leaf = null;
    }
}
