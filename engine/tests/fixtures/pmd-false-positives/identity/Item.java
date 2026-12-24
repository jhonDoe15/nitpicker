package p;

import java.util.Objects;

class Item {
    Item held;

    boolean self(Item other) { return other == this; }
    boolean notSelf(Item other) { return this != other; }
    boolean fast(Item a, Item b) { return a == b || (a != null && a.equals(b)); }
    boolean ordered(Item a, Item b) { return a == b || (a != null && a.compareTo(b) == 0); }
    boolean utility(Item a, Item b) { return b == a || Objects.equals(a, b); }
    boolean differ(Item a, Item b) { return a != b && !a.equals(b); }
    boolean guarded(Item a, Item b) { return a == b || (a != null && b != null && a.equals(b)); }

    boolean plain(Item a, Item b) { return a == b; }
    boolean otherPair(Item a, Item b, Item c) { return a == b || a.equals(c); }
    boolean wrongJoin(Item a, Item b) { return a == b && a.equals(b); }
    boolean optional(Item a, Item b, boolean loose) { return a == b || (loose && a.equals(b)); }
    boolean asked(Item a, Item b) { return a == b || (a.isLoose() && a.equals(b)); }
    boolean negated(Item a, Item b) { return a == b || !a.equals(b); }
    boolean notNegated(Item a, Item b) { return a != b && a.equals(b); }
    boolean fieldOfOther(Item a, Item b) { return a == b || b.held.equals(b); }
    boolean custom(Item a, Item b, Item c) { return a == b || c.equals(a, b); }

    boolean equals(Item first, Item second) { return false; }
    boolean isLoose() { return false; }
    int compareTo(Item other) { return 0; }
    @Override public boolean equals(Object other) { return other instanceof Item; }
    @Override public int hashCode() { return 0; }
}
