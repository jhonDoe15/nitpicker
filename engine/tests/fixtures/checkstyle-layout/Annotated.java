package c;

import java.util.*;

public class C<K extends Comparable<K>, V>
{
    private final Map<K, List<? super V>> map = new HashMap<K, List<? super V>>();
    private volatile @Nullable String name;
    private @Nullable String @NonNull [] arr;
    char[] cs = "abc".toCharArray(), ds = null;

    public C()
    {
        this(null, 0);
    }

    protected <T> C(@NotNull T t, int... xs) throws IOException
    {
        super(t);
        if (xs.length == 0)
        {
            return;
        }
        else if (t == null)
        {
            name = "x";
        }
        else
        {
            name = "y";
        }
        for (int i = 0; i < 3; i++)
        {
            arr[i] = null;
        }
        try
        {
            foo();
        }
        catch (final IOException | RuntimeException e)
        {
            log(e);
        }
        finally
        {
            bar();
        }
        do
        {
            i--;
        }
        while (i > 0);
        while (true)
        {
            break;
        }
    }

    /* block comment */
    public static <A, B extends A> Map<A, B> of(A a, B b)
    {
        // comment
        return Map.of(a, b); // trailing
    }

    void receiver(@Ann C<K, V> this, int a)
    {
        int x = a >>> 2;
        x >>>= 1;
        x = x >> 1 << 2;
        x += 1;
        x -= -1;
        x *= +2;
        x /= 3;
        x %= 4;
        x &= 5;
        x |= 6;
        x ^= 7;
        x <<= 1;
        x >>= 1;
        boolean b = !(x >= 1) && x <= 2 | x != 3 ^ true & false;
        String s = (String) null + 'c' + "d";
        Object o = (Runnable & Serializable) () -> { };
        List<String>[] ls = new List[3];
        int[] q = {}, r = {1}, z = { 1, 2 };
        int e = q[0] + r[x + 1];
        var y = b ? x : a > 3 ? 1 : 2;
        foo(a -> b, (int p, int k) -> p + k, (var p, var k) -> {
            return p;
        });
        List<Map<String, Integer>> deep = new ArrayList<Map<String, Integer>>();
        Class<?> c = String[].class;
        Class<?> d = int.class;
        Supplier<List<String>> sup = ArrayList<String>::new;
        Outer.Inner<String>.Deep<Integer> dd = null;
        o = super::toString;
        o = this.map.get(a).stream().map(C::<String>go).toList();
        if (o instanceof final String str && str.length() > 2 || o instanceof List<?> l) {
            foo();
        }
        assert x > 1;
        assert x > 1 : "a" + x;
        throw new RuntimeException("x", new Exception());
    }

    abstract static class In implements A, B
    {
        abstract int[] m()[];

        native void n();

        public synchronized strictfp void o() { }
    }

    public interface Fn<T, R> extends Function<T, R>
    {
        int CONST = 1;

        default void a()
        {
            foo();
        }

        private static void b()
        {
        }

        R apply(T t) throws Exception;
    }

    enum One
    {
        A, B, C;
    }

    enum Two {
        A("a") { void x() { } }, B, @Deprecated C,
    }

    enum Three { A, B }

    @interface Cfg
    {
        Class<?>[] value() default {};

        Other other() default @Other(1);
    }
}

final class Second {
}

interface Third {}
