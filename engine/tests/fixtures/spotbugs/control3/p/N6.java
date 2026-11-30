package p;
public class N6 {
    String s = "expected";
    N6(int t, Object o) {
        if (o instanceof String str && str.equals(s)) { }
    }

    void effectfulBody(Object o) {
        if (o instanceof String str && str.equals(s)) { System.out.println(); }
    }

    void disjunction(Object o) {
        if (!(o instanceof String str) || str.equals(s)) { }
        System.out.println();
    }
}
