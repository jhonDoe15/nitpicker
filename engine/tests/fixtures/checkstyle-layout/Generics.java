package a.b;

import java.util.*;
import java.util.function.Function;
import static java.util.stream.Collectors.toList;

/** Doc. {@link Function} */
public sealed interface A<T extends Comparable<T> & java.io.Serializable> permits A.P, A.Q, A.R {
    record P<T extends Comparable<T> & java.io.Serializable>(int x, @Deprecated String... ys) implements A<T> {
        P {
            if (x < 0) {
                throw new IllegalArgumentException("neg");
            }
        }

        P(int x) {
            this(x, new String[] {"a", "b"});
        }

        static int count;
    }

    record Q<T extends Comparable<T> & java.io.Serializable>() implements A<T> {}

    non-sealed class R<T extends Comparable<T> & java.io.Serializable> implements A<T> {
        private final Map<String, List<int[]>> m = new HashMap<>();
        private int[][] grid = {
            {1, 2, 3},
            {4, 5, 6},
        };

        {
            m.put("x", null);
        }

        static {
            System.out.println("static");
        }

        R() {}

        <U> R(U u) {
            super();
        }

        int sw(Object o, int k) {
            int r = switch (o) {
                case null -> 0;
                case P<?>(int x, String[] ys) when x > 0 && ys.length == 0 -> x;
                case P<?>(var _, _) -> {
                    int y = 1;
                    yield y + 2;
                }
                case String s when s.length() > 3 -> s.length();
                case Integer i -> i;
                case Color c when c == Color.RED -> 5;
                case null, default -> throw new IllegalStateException();
            };
            switch (k) {
                case 1, 2, 3 -> System.out.println("a");
                case 4 -> {
                    System.out.println("b");
                }
                case 5 -> {}
                default -> {
                }
            }
            switch (k) {
                case 1:
                case 2:
                    r++;
                    break;
                case 3: {
                    r--;
                    break;
                }
                default:
                    r += 2;
            }
            return r;
        }

        String text() {
            String a = """
                hello
                  world \
                """;
            String b = String.format("""
                hello %s
                """, a);
            return """
                <a>
                </a>""".strip() + b;
        }

        Function<Integer, Function<Integer, Integer>> f() {
            return a -> b -> {
                return a + b;
            };
        }

        void loops() {
            for (int i = 0, j = 10; i < j; i++, j--) {
                if (i == 3) {
                    continue;
                } else if (i == 4) {
                    break;
                } else {
                    i++;
                }
            }
            for (;;) {
                break;
            }
            outer:
            for (final String s : List.of("a")) {
                while (true) {
                    break outer;
                }
            }
            int n = 0;
            do {
                n++;
            } while (n < 3);
            synchronized (this) {
                n--;
            }
            assert n > 0 : "message";
        }

        void tries() throws Exception, Error {
            try (var in = new java.io.FileInputStream("a");
                var out = new java.io.FileOutputStream("b")) {
                in.transferTo(out);
            } catch (IllegalStateException | IllegalArgumentException e) {
                throw e;
            } catch (Exception _) {
                // ignored
            } finally {
                System.gc();
            }
        }

        void lambdas(List<String> l) {
            l.stream()
                .filter(s -> !s.isEmpty())
                .map(s -> {
                    String t = s.trim();
                    return t;
                })
                .map(String::length)
                .collect(toList());
            Runnable r = () -> {};
            Runnable q = () -> System.out.println(
                "x");
            Comparator<String> c = new Comparator<>() {
                @Override
                public int compare(String a, String b) {
                    return a.compareTo(b);
                }
            };
            boolean z = l.size() > 3
                && l.isEmpty()
                || l.contains("a") ? true : false;
            Object o = (Object & java.io.Serializable) l;
            if (o instanceof P<?>(int x, var ys) && x > 1) {
                r.run();
            }
            if (!(o instanceof String str)) {
                return;
            }
            var arr = new int[3][];
            int[] w = new int[] {1, 2, 3};
            foo(1, new int[] {1, 2}, (a, b) -> a + b,
                2);
        }

        @SuppressWarnings({"a", "b"})
        @Deprecated(since = "1", forRemoval = true)
        public static <X extends Exception, Y> X generic(
                Class<? extends X> c, final Y... ys)
                throws X {
            return Collections.<X>emptyList().get(0);
        }
    }

    enum Color {
        RED(1) {
            @Override
            int v() {
                return 1;
            }
        },
        GREEN,
        BLUE(3);

        private final int x;

        Color() {
            this(0);
        }

        Color(int x) {
            this.x = x;
        }

        int v() {
            return x << 2 | 3 & ~x ^ 5 % 2;
        }
    }

    @interface Ann {
        int value() default 1;

        String[] names() default {"a", "b"};
    }
}
