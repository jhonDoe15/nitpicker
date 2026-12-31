package sample.shapes;

import static java.util.Objects.requireNonNull;
import static java.util.stream.Collectors.toList;

import java.io.IOException;
import java.util.*;
import java.util.function.Function;

@Deprecated
@SuppressWarnings({"unchecked", "rawtypes"})
public final class Declarations<T extends Comparable<T> & java.io.Serializable, U>
        extends AbstractList<T> implements Iterable<T>, java.io.Serializable {
    private static final long serialVersionUID = 1L;
    int a, b = 2, c[] = {1, 2, 3};

    @Nullable
    private Map<String, List<Function<? super T, ? extends Optional<U>>>>
            handlersByVeryLongDescriptiveNameOfTheKind = new HashMap<>();

    static {
        System.out.println("once");
    }

    {
        a = 1;
    }

    public Declarations(
            final T first,
            @Nullable U second,
            Map<String, ? extends Collection<T>> othersWithNames,
            int... rest)
            throws IOException, IllegalStateException {
        super();
        requireNonNull(first);
    }

    @Override
    public T get(int index) {
        return null;
    }

    @Override
    public int size() {
        return 0;
    }

    abstract static class Shape {
        abstract double area();

        protected native void draw();
    }

    enum Color {
        RED,
        GREEN,
        BLUE
    }

    enum Operation implements Function<Integer, Integer> {
        PLUS("+") {
            @Override
            public Integer apply(Integer x) {
                return x + 1;
            }
        },
        MINUS("-") {
            @Override
            public Integer apply(Integer x) {
                return x - 1;
            }
        };
        private final String sign;

        Operation(String sign) {
            this.sign = sign;
        }
    }

    record Point(int x, int y) implements Comparable<Point> {
        Point {
            if (x < 0) throw new IllegalArgumentException();
        }

        @Override
        public int compareTo(Point other) {
            return Integer.compare(x, other.x);
        }
    }

    sealed interface Node permits Leaf, Branch {}

    record Leaf(String value) implements Node {}

    record Branch(
            @Nullable Node left,
            Node right,
            List<Map<String, Integer>> countsOfEveryKindBelowTheBranch)
            implements Node {}

    @interface Marker {
        String value() default "none";

        Class<?>[] types() default {};

        int level() default 1;
    }

    <R extends Number> List<R> convert(
            List<? extends T> values, Function<? super T, ? extends R> conversion) {
        return values.stream().map(conversion).collect(toList());
    }

    interface Visitor<R> {
        R visitLeaf(Leaf leaf);

        default R visit(Node node) {
            return null;
        }

        private static void helper() {}
    }

    public static java.util.concurrent.CompletableFuture<
                    java.util.Map<java.lang.String, java.lang.Integer>>
            computeEverythingAtOnce(String name) {
        return null;
    }
}
