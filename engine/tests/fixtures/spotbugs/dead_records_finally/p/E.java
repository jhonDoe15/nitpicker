package p;
public class E {
    record P(Object a) {}
    static class C1 { public boolean equals(Object o) { switch (o) { case P(String s) -> { return true; } case Long l -> { return false; } default -> { return false; } } } }
    static class C2 { public boolean equals(Object o) { if (o instanceof P(String s) && s != null) { return true; } return false; } }
    static class C3 { public boolean equals(Object o) { try { return o instanceof Integer; } finally { Object z = o; boolean b = z instanceof String; } } }
    static class C4 { public boolean equals(Object o) { Object x = o != null ? o : o; return x instanceof Integer; } }
    static class C5 { public boolean equals(Object o) { switch (o) { case P(var s) -> { return true; } case Long l -> { return false; } default -> { return false; } } } }
}
