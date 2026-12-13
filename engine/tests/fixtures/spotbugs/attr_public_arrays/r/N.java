package r;
public class N {
    public static class Nested { public String[] arr = new String[1]; void w() { arr[0] = "n"; } }
    public String[] lateLambda = new String[1];
    void w() { java.util.stream.IntStream.range(0, 1).forEach(i -> lateLambda[i] = "x"); }
}
