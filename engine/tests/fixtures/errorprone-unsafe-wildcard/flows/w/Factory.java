package w; public class Factory { public static <U> Sub<U> sub() { return null; } public static <U> void run(Maker<U> m) {} public static Holder<Integer> holder() { return null; } }
