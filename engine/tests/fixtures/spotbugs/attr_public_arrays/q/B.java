package q;
public class B {
    public final int[] arr = new int[2];
    public final java.util.List<String> names = new java.util.ArrayList<>();
    public B() { arr[0] = 1; names.add("ctor"); }
    static class Inner { public int[] nested = new int[1]; void w() { nested[0] = 1; } }
    void other(p.A a) { a.ints[0] = 9; a.list.add("o"); }
}
