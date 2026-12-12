package m;

@Deprecated
public class Old {
    @Deprecated public static final int F = 1;
    public static final int OK = 2;
    public int v;

    public record P(Old a, int b) {}
}

interface Co {
    @Deprecated int K = 3;
}

enum Color {
    RED,
    @Deprecated GREEN
}

class Base {
    @Deprecated public static void st() {}
    @Deprecated(forRemoval = true) public static void gone(int x) {}
    public static void fine() {}
}

class Outside {
    public class In {
        @Deprecated public In() {}
    }

    public static class Nest {
        @Deprecated public Nest() {}
    }
}

record R(@Deprecated int a, String s, @Deprecated(forRemoval = true) long gone) {}

record Explicit(@Deprecated int b) {
    public int b() {
        return b;
    }
}
