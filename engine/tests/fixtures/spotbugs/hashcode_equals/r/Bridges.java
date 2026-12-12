package r;

public class Bridges {
    public static class Bridged extends Hidden { int a; }
    public static final class Again extends Hidden { }
    static class NotPublic extends Hidden { int a; }
    public static class Hashes extends HiddenHash { int a; }
    public static class Fixed extends HiddenFinal { int a; }
    public static class Own extends HiddenFinal { int a; public boolean equals(Object o) { return o instanceof Own && ((Own) o).a == a; } }
    public static class Over extends HiddenOver { int a; }
}

class HiddenHash {
    public boolean equals(Object o) { return o instanceof HiddenHash; }
    public int hashCode() { return 1; }
}

abstract class HiddenFinal {
    public boolean equals(Object o) { return o instanceof HiddenFinal; }
    public final int hashCode() { return 1; }
}

class HiddenOver extends Kids.Plain {
    public boolean equals(Object o) { return o instanceof HiddenOver && o.hashCode() == 3; }
}
