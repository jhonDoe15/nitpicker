import java.util.*;

class Varargs {
    static <T> void collect(T... values) {}
    static void objects(Object... values) {}
    static int[] field;

    void arrays(int[] numbers, long[] longs, byte[] third, char[] chars) {
        Arrays.asList(numbers);
        Arrays.asList(longs);
        Arrays.asList(third);
        Arrays.asList(chars);
        collect(numbers);
        Collections.addAll(new ArrayList<>(), numbers);
        objects(numbers);
        Arrays.asList(numbers, numbers);
        Arrays.asList((Object) numbers);
        Arrays.<Object>asList(numbers);
        Arrays.asList(new int[]{1, 2});
        Arrays.asList(field);
        Arrays.asList(new int[][]{numbers});
        List.of(numbers);
    }
    void more(boolean[] flags, Integer[] boxed) {
        Arrays.asList(flags);
        Arrays.asList(boxed);
    }
    static void local() {
        double[] data = { 1.0 };
        Arrays.asList(data); Arrays.asList(data);
    }
}
