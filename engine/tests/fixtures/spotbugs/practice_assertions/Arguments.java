import java.util.List;
import java.util.function.Function;

public class Arguments {
    int size;
    static boolean ok(Object x) { return x != null; }
    public void notNull(Object a) { assert a != null; }
    public void isNull(Object a) { assert a == null; }
    public void flipped(Object a) { assert null != a; }
    public void message(Object a) { assert a != null : "a"; }
    public void messageOfArgument(Object a) { assert size > 0 : "a" + a; }
    public void range(int a) { assert a > 0; }
    public void rangeTwo(int a, int b) { assert a > b; }
    public void rangeField(int a) { assert a > size; }
    public void rangeFieldFlipped(int a) { assert size < a; }
    public void longRange(long a) { assert a >= 0; }
    public void doubleRange(double a) { assert a >= 0; }
    public void flag(boolean a) { assert a; }
    public void notFlag(boolean a) { assert !a; }
    public void call(Object a) { assert ok(a); }
    public void callNot(Object a) { assert !ok(a); }
    public void method(String a) { assert a.isEmpty(); }
    public void methodNot(String a) { assert !a.isEmpty(); }
    public void lengthOf(String a) { assert a.length() > 0; }
    public void size(List<String> a) { assert a.size() == 3; }
    public void arrayLength(int[] a) { assert a.length > 2; }
    public void arrayElement(int[] a) { assert a[0] > 2; }
    public void equal(String a) { assert a.equals("x"); }
    public void equalFlipped(String a) { assert "x".equals(a); }
    public void instance(Object a) { assert a instanceof String; }
    public void and(Object a, Object b) { assert a != null && b != null; }
    public void or(Object a, Object b) { assert a != null || b != null; }
    public void fieldOnly() { assert size > 0; }
    public void fieldWith(Object a) { assert size > 0; }
    public void local(int a) { int b = a + 1; assert b > 0; }
    public void localOfCall(String a) { String b = a.trim(); assert b != null; }
    public void copied(Object a) { Object b = a; assert b != null; }
    public void sum(int a) { assert a + 1 > 0; }
    public void reassigned(int a) { a = size; assert a > 0; }
    public void later(int a) { System.out.println(a); assert a > 0; }
    public void inIf(int a) { if (size > 0) { assert a > 0; } }
    public void inElse(int a) { if (a > 0) { size = 1; } else { assert a == 0; } }
    public void falseAfter(int a) { if (a > 0) { size = 1; } else { assert false; } }
    public void falseMessage(int a) { if (a > 0) { size = 1; } else { assert false : a; } }
    public void falseCall(int a) { if (a > 0) { size = 1; } else { assert false : "x" + a; } }
    public void twice(Object a, Object b) { assert a != null; assert b != null; }
    public void twoLines(Object a, Object b) {
        assert a != null;
        assert b != null;
    }
    void packagePrivate(Object a) { assert a != null; }
    protected void prot(Object a) { assert a != null; }
    private void priv(Object a) { assert a != null; }
    public static void stat(Object a) { assert a != null; }
    public static void statSecond(int x, Object a) { assert a != null; }
    public static void afterLong(long x, Object a) { assert a != null; }
    public Arguments(Object a) { assert a != null; }
    public Arguments(int a) { assert a > 0; }
    public final void fin(Object a) { assert a != null; }
    public void lambda(List<String> a) { a.forEach(x -> { assert x != null; }); }
    public void captured(Object a) { Runnable r = () -> { assert a != null; }; r.run(); }
    public void loop(List<String> a) { for (String s : a) { assert s != null; } }
    public void loopIndex(int a) { for (int i = 0; i < a; i++) { assert i < a; } }
    public void multi(Object a) {
        assert
            a
                != null;
    }
    public void ternary(int a) { assert a > 0 ? size > 0 : size < 0; }
    public void cast(Object a) { assert ((String) a) != null; }
    public void boxed(Integer a) { assert a > 0; }
    public void boxedNull(Integer a) { assert a != null; }
    public void chars(char a) { assert Character.isDigit(a); }
    public void enums(Thread.State a) { assert a == Thread.State.NEW; }
    public void sw(Thread.State a) { switch (a) { case NEW: size = 1; break; default: assert false; } }
    public void same(Object a, Object b) { assert a == b; }
    public void thisSame(Object a) { assert this != a; }
    public void nested(Object a) { assert ok(ok(a)); }
    public void wrapped(Object a) { assert ok(List.of(a)); }
    public void chain(String a) { assert a.trim().length() > 0; }
    public void chainTwo(List<String> a) { assert a.get(0) != null; }
    public void contains(List<String> a, String b) { assert a.contains(b); }
    public void containsField(String b) { assert names.contains(b); }
    List<String> names;
    static class Inner { public void m(Object a) { assert a != null; } }
    private static class Hidden { public void m(Object a) { assert a != null; } }
    interface Face { default void m(Object a) { assert a != null; } }
    enum Kind { A; public void m(Object a) { assert a != null; } }
    record Rec(Object a) { public Rec { assert a != null; } public void m(Object b) { assert b != null; } }
    Object anon = new Object() { public void m(Object a) { assert a != null; } };
}
class Outside {
    public void m(Object a) { assert a != null; }
    Function<Object, Object> f = a -> { assert a != null; return a; };
}
