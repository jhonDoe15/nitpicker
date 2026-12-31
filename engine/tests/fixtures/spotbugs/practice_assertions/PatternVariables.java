import java.util.Objects;

public class PatternVariables {
    record Pair(Object left, Object right) {}

    public void joined(Object o) { assert o instanceof String s && Objects.nonNull(s); }

    public void compared(Object o) {
        if (o instanceof Integer n) {
            assert n > 0;
        }
    }

    public void after(Object o) {
        if (!(o instanceof String s)) return;
        assert s != "x";
    }

    public void read(Object o) {
        if (o instanceof String s) {
            assert s.isEmpty();
        }
    }

    public void switched(Object o) {
        switch (o) {
            case String s -> { assert Objects.nonNull(s); }
            case Integer n -> { assert n.equals(3); }
            default -> { }
        }
    }

    public void computed(Object o) {
        if (o.toString() instanceof String s) {
            assert s != "";
        }
    }

    public void taken(Object o) {
        if (o instanceof Pair(String left, Object right)) {
            assert left != right;
        }
    }

    public void explained(int given) {
        assert /* why */ given > 0;
        assert // why
            given > 1 : "no";
    }

    int count;

    void stepped() {
        assert ++ /* next */ count > 0;
        assert !on && (on = true);
        assert on |= true;
    }

    boolean on;
}
