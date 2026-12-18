package shop.scope;

/** A private setter, which no subclass can override, called with null in its own class: barrow is not reported. */
public class Wheelbarrow {
    private static final ThreadLocal<Wheelbarrow> barrow = new ThreadLocal<>();

    private void haul(Wheelbarrow load) {
        barrow.set(load);
    }

    void take() {
        haul(this);
    }

    void tip() {
        haul(null);
    }
}
