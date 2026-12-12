package v;

public class Nested {
    public static class In extends Base { }
    protected static class In2 extends Base { }
    static class In3 extends Base { }
    public static class In4 extends BaseMid { }
    protected static class P2 extends BaseMidEq { }
    protected static class P4 extends BaseH { int f; public boolean equals(Object o) { return o != null; } }
    public static class P5 extends BaseH { int f; public boolean equals(Object o) { return o != null; } }
    public class Inner extends Base { }
    protected class Inner2 extends Base { }
    public static class SubPub extends Pub { }
    protected static class Pm extends Base { }
    protected static class Pn extends Pm { }
    public static class Po extends Pm { }
    static class N extends Pub { }
    Object made() { return new Pub() { }; }
}
