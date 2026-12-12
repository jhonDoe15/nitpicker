package m;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import static java.util.Arrays.asList;
import static java.lang.Math.PI;
import static java.lang.Math.*;

public class Qualified {
    static final int FIRST = Qualified.SECOND + 1;
    static final int SECOND = 2;
    static final int THIRD = Qualified.SECOND + 1;

    private java.util.List<java.lang.String> names = new java.util.ArrayList<>();
    private java.util.Map.Entry<String, String> entry;
    private java.lang.@Deprecated Object marked;
    private java.util.concurrent.TimeUnit unit;
    private Qualified.Inner inner;

    double area(double r) {
        return Math.PI * r * r + Math.abs(r);
    }

    List<String> words() {
        return java.util.Arrays.asList("a", "b");
    }

    Object order(List<String> list) {
        Collections.sort(list);
        return Collections.emptyList();
    }

    void shadowed() {
        String List = "";
        java.util.List<String> kept = new ArrayList<>();
    }

    static class Inner {
        Object outer() {
            return Qualified.SECOND + m.Qualified.THIRD;
        }
    }

    static class Child extends ArrayList<String> {
        java.util.AbstractList<String> self() {
            return this;
        }
    }
}
