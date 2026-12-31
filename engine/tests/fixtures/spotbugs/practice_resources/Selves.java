public class Selves {
    Object qualified() { return Selves.this.getClass().getResource("a"); }

    public static class Rooted {
        Object one() { return getClass().getResource("/a.txt"); }
        Object two() { return getClass().getResource("b.txt"); }
    }

    public class Inner {
        Object outer() { return Selves.this.getClass().getResource("a"); }
        Object later() { return Inner.this.getClass().getResource("b"); }
    }
}
