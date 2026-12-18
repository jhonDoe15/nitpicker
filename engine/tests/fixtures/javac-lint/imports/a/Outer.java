package a;

@Deprecated
public class Outer {
    @Deprecated
    public static class Nested {}
    public static class Plain {}
    @Deprecated
    public static final int LIMIT = 1;
    public static void go() {}
}
