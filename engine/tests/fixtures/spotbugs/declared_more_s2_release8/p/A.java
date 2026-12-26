package p;
public class A {
    static class Base { int z; void m() {} }
    class ReadsSuper extends Base { int g() { return z; } }
    class EmptySub extends Base { }
    class CallsSuper extends Base { void g() { m(); } }
    class OverSub extends Base { void m() {} }
    class ExtObj extends Object { }
}
