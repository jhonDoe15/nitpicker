package p;
public class A {
    static class Base { }
    class U1 extends Other.Nested { }
    class U2 extends Base { }
    class U3 extends A { }
    private static class PBase { }
    class U4 extends PBase { }
}
class Other { static class Nested { } }
