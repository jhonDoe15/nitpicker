package p;

import java.util.*;
import java.util.function.*;

public class C<T> {
    T value;
    List<String> names = new ArrayList<>();
    List<?> some;
    Map<String, List<Integer>> map;
    static <U> U make() { return null; }
    <V extends Number> V num(V v) { return v; }
    void f(Object o, String s, int i, long l, Integer boxed, char c, byte b, T t, List raw, String[] arr) {
        String a1 = (String) s;
        Object a2 = (Object) s;
        int a3 = (int) i;
        long a4 = (long) i;
        int a5 = (int) 5;
        long a6 = (long) 5;
        char a7 = (char) 'x';
        byte a8 = (byte) b;
        int a9 = (Integer) boxed;
        Integer a10 = (Integer) i;
        String a11 = (String) names.get(0);
        Object a12 = (List<String>) names;
        Object a13 = (List) names;
        Object a14 = (List<?>) some;
        Object a15 = (Collection<String>) names;
        T a16 = (T) t;
        T a17 = (T) value;
        String a18 = (String) C.make();
        Integer a19 = (Integer) num(boxed);
        List<Integer> a20 = (List<Integer>) map.get("k");
        Runnable a21 = (Runnable) () -> {};
        Function<String, String> a22 = (Function<String, String>) String::trim;
        String a23 = (String) (s);
        String a24 = ((String) s).trim();
        String a25 = (String) (b > 0 ? s : "y");
        String[] a27 = (String[]) arr;
        Object a28 = (Object) arr;
        String a29 = (String) "lit";
        String a30 = (String) (s + i);
        int a31 = (int) (i + 1);
        long a32 = (long) (i + 1L);
        double a33 = (double) 1.0;
        float a34 = (float) 1.0;
        boolean a35 = (boolean) (i > 0);
        String a36 = (String) this.names.iterator().next();
        Object a37 = (Object) (Object) s;
        int a38 = (int) a5;
        var a39 = (String) s;
        String a40 = (String) Objects.requireNonNull(s);
        String a41 = (String) Optional.of(s).get();
        Object a42 = (Comparable<String>) s;
        Object a43 = (Object & Comparable<?>) s;
        Object a44 = (C<T>) this;
        Object a45 = (C) this;
        String a46 = (String) raw.get(0);
        Object a47 = (Object) raw.get(0);
        java.lang.invoke.MethodHandle mh = null;
        try { String a48 = (String) mh.invokeExact(s); } catch (Throwable e) {}
        StringBuilder sb = new StringBuilder();
        StringBuilder a49 = (StringBuilder) sb.append("x");
        Object a50 = (Object) null;
        String a51 = (String) null;
        g((String) s);
        g((Object) s);
        Supplier<String> sup = () -> (String) s;
        for (String n : names) { String a53 = (String) n; }
        if (o instanceof String str) { String a54 = (String) str; }
        int a55 = (int) c;
        char a56 = (char) (c + 1);
        Object a57 = (Iterable<String>) (List<String>) names;
    }
    void g(Object o) {}
    void g(String s) {}
}
