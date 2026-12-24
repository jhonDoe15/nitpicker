package p;

class Tree {
    Tree parent;

    boolean isRoot(Tree root) { return parent == root; }
    static boolean leaf(Leaf leaf, Tree tree) { return leaf != tree; }
    static boolean scope(Scope left, Scope right) { return left == right; }

    static boolean price(Price left, Price right) { return left == right; }
    static boolean amount(Amount left, Amount right) { return left == right; }
    static boolean text(String left, String right) { return left == right; }
    static boolean number(Number left, Number right) { return left == right; }
    static boolean point(Point left, Point right) { return left == right; }
    static boolean missing(Missing left, Missing right) { return left == right; }
    static <T> boolean any(T left, T right) { return left == right; }
    static boolean tagged(Tagged left, Tagged right) { return left == right; }
    static boolean unread(Unread left, Unread right) { return left == right; }

    static <T extends Leaf> boolean bound(T left, T right) { return left == right; }
    static boolean ordering(Order left, Order right) { return left == right; }
}

class Leaf extends Tree {}

interface Scope {}

interface Price {}

class Amount implements Price {
    @Override public boolean equals(Object other) { return other instanceof Amount; }
    @Override public int hashCode() { return 0; }
}

record Point(int x, int y) {}

interface Tagged {}

class Label extends Amount implements Tagged {}

class Unread extends com.lib.ValueObject {}

interface Order {}

class ByName implements Order, java.util.Comparator<String> {
    @Override public int compare(String left, String right) { return left.compareTo(right); }
}
