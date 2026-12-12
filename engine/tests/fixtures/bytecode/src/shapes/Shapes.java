package shapes;

import java.io.Closeable;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.function.Supplier;
import shapes.Marks.Checked;
import shapes.Marks.Hidden;
import shapes.Marks.Level;
import shapes.Marks.Quiet;
import shapes.Marks.Seen;

@Seen(b = 7, z = false, c = '\n', s = -3, i = 1 << 20, j = Long.MIN_VALUE, f = Float.NaN, d = -0.0, text = "a b\\c",
    type = Shapes.Inner.class, level = Level.HIGH, nested = @Hidden, numbers = {}, flags = {true, false},
    types = {long[][].class})
@Hidden(names = "one")
public class Shapes<T extends Comparable<T>> implements Closeable {
    public static final int LIMIT = 40_000;
    public static final long WIDE = 1L << 40;
    public static final double RATE = 0.1;
    public static final float HALF = 0.5f;
    public static final String NAME = "shapes";
    @Deprecated @Seen protected volatile List<? extends T> items = new ArrayList<>();
    private final Object lock = new Object();

    public class Inner {
        long total;

        Inner(long start) {
            total = start;
        }
    }

    record Pair(@Seen(i = 9) int left, String right) {}

    interface Named {
        String name();

        default String shout() {
            return name().toUpperCase();
        }
    }

    @Deprecated
    public Shapes() {}

    static long arithmetic(int a, long b, float c, double d, @Seen @Hidden(names = "p") short e, final char g) {
        long sum = a + b;
        double scaled = (c * d) / (e + 1) - g;
        sum <<= 3;
        sum ^= (long) scaled;
        int small = (byte) a;
        small += 1000;
        small++;
        return sum % 7 > small ? -sum : sum >>> 2;
    }

    static int table(int key) {
        switch (key) {
            case 1:
                return 10;
            case 2:
            case 3:
                return 20;
            case 4:
                key++;
            default:
                return key;
        }
    }

    static String lookup(String key, Level level) {
        String found = switch (key) {
            case "one" -> "1";
            case "two", "three" -> "2";
            default -> key.isEmpty() ? null : key;
        };
        return switch (level) {
            case LOW -> found;
            case HIGH -> found + level;
        };
    }

    int tryAll(Supplier<Integer> source) throws IOException {
        int result = 0;
        try {
            result = source.get();
        } catch (IllegalStateException | IllegalArgumentException failed) {
            result = -1;
        } catch (RuntimeException failed) {
            throw new IOException(failed);
        } finally {
            synchronized (lock) {
                result += LIMIT;
            }
        }
        return result;
    }

    long resources(Shapes<T> other) throws IOException {
        try (Shapes<T> first = other; Closeable second = () -> {}) {
            return first.items.size() + (second == null ? 0L : WIDE);
        }
    }

    Function<String, Supplier<List<String>>> lambdas(int captured) {
        Function<Object, String> text = String::valueOf;
        Supplier<Inner> inner = () -> new Inner(captured);
        return prefix -> () -> {
            List<String> made = new ArrayList<>();
            made.add(prefix + text.apply(inner.get().total) + captured + RATE + HALF + NAME);
            return made;
        };
    }

    Object arrays(int size) {
        int[][][] cube = new int[size][2][];
        long[] longs = {1L, 2L, WIDE};
        Object[] objects = new String[size];
        double[] rates = new double[] {RATE};
        cube[0][1] = new int[] {longs.length, (int) rates[0]};
        objects[0] = int.class;
        char[] letters = new char[3];
        letters[1] += 'a';
        return objects.length > 0 ? cube : Shapes[].class;
    }

    int loops(List<@Checked String> names, Map<String, @Quiet Integer> counts) {
        int total = 0;
        for (@Checked String name : names) {
            @Quiet Integer count = counts.get(name);
            if (count == null) {
                continue;
            }
            for (int i = 0; i < count; i++) {
                total += i;
                if (total > LIMIT) {
                    break;
                }
            }
        }
        do {
            total--;
        } while (total > 100 && !names.isEmpty());
        return total;
    }

    Object anonymous(T value) {
        class Local implements Named {
            public String name() {
                return String.valueOf(value);
            }
        }
        Named other = new Named() {
            public String name() {
                return new Local().shout();
            }
        };
        return value instanceof Comparable<?> comparable && other != null ? comparable : new Pair(1, other.name());
    }

    static void many(int a0, int a1, int a2, int a3, long l4, double d6) {
        Object o8 = null, o9 = a0, o10 = a1;
        long big = l4 + (long) d6;
        if (o8 == o9 || o10 != null) {
            big += a2 * a3;
        }
        assert big != 0 : "zero";
    }

    native int absent();

    @Override
    public void close() throws IOException {}
}
