package d;

@ExtendWith(MockitoExtension.class)
@SpringBootTest(
    classes = App.class,
    webEnvironment = RANDOM_PORT)
class D {

    @Mock Repo repo;
    @Mock
    private Svc svc;

    static final Logger LOG = LoggerFactory
        .getLogger(D.class);

    static final Comparator<P> CMP = Comparator
        .comparing(P::name)
        .thenComparing(P::age, Comparator.reverseOrder());

    static final Set<String> SET = new HashSet<>(Arrays.asList(
        "a",
        "b"));

    @ParameterizedTest
    @CsvSource({
        "a, b",
        "c, d"
    })
    void test(String a, String b) throws Exception {
        when(repo.find(any()))
            .thenReturn(Optional.of(new P("a", 1)));
        mvc.perform(get("/a/{id}", 1)
                .param("a", "b")
                .contentType(JSON))
            .andExpect(status().isOk())
            .andExpect(jsonPath("$.a").value("b"));
        P p = P.builder()
            .name("a")
            .items(List.of(
                Item.of(1),
                Item.of(2)))
            .age(3)
            .build();
        assertThat(p)
            .extracting(P::name,
                P::age)
            .containsExactly("a", 3);
        verify(svc, times(1)).call(argThat(x -> {
            assertEquals("a", x.name());
            return true;
        }));
        assertThrows(IllegalStateException.class, () -> {
            svc.call(null);
        });
        var map = new HashMap<String, Function<Integer, Integer>>() {
            {
                put("a", x -> x + 1);
            }
        };
        String json =
            """
            {
              "a": 1
            }
            """;
        call("""
            x""", """
            y""");
        long total = items.stream()
            .filter(i -> i.price() > 10
                && i.name() != null)
            .mapToLong(i ->
                i.price() * 2)
            .sum();
        if (total > 1 && (p == null ||
            p.age() == 3)) {
            LOG.info("a {} b {}",
                total, p);
        }
        String s = total > 1 ? "a"
            : total > 2 ? "b"
            : "c";
        return;
    }

    static Stream<Arguments> args() {
        return Stream.of(
            Arguments.of("a", 1),
            // comment
            Arguments.of("b", 2)
        );
    }

    private <T extends Comparable<? super T>> Optional<T> max(
        Collection<? extends T> xs,
        @Nullable T def) {
        T best = def;
        for (T x : xs) {
            best = best == null || x.compareTo(best) > 0 ? x : best;
        }
        return Optional.ofNullable(best);
    }

    Object nested(Object o) {
        return switch (o) {
            case A(B(var b), _) when b instanceof String s && !s.isEmpty() -> switch (s) {
                case "x" -> 1;
                default -> {
                    for (int i = 0; i < 3; i++) {
                        if (i > 1) {
                            yield i;
                        }
                    }
                    yield 2;
                }
            };
            case int[] ia when ia.length > 1 -> ia[0];
            case Type.Sub sub -> sub;
            case Kind.A, Kind.B -> null;
            default -> {
                run(() -> {
                    switch (o) {
                        case null -> { }
                        default -> run();
                    }
                });
                yield 3;
            }
        };
    }

    int old(int k) {
        int r = switch (k) {
            case 1:
            case 2:
                yield 3;
            default:
                System.out.println(k);
                yield 4;
        };
        switch (k) {
            case 1: {
                foo();
            }
            break;
            case 2:
                // fallthrough
            default:
                bar();
        }
        return r;
    }

    record Range(
        int lo,
        int hi
    ) implements Comparable<Range> {
        static final Range EMPTY = new Range(0, 0);

        Range {
            Objects.requireNonNull(lo);
        }

        @Override
        public int compareTo(Range o) {
            return Integer.compare(lo, o.lo);
        }
    }

    sealed interface Expr
        permits Expr.Add,
            Expr.Num {
        record Add(Expr l, Expr r) implements Expr {}

        record Num(int v) implements Expr {}
    }
}
