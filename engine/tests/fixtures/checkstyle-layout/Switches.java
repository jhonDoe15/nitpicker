package a.b;

import java.util.List;
import java.util.Map;

/**
 * Doc.
 *
 * @param <T> the type
 */
@Entity
@Table(name = "b", indexes = {
    @Index(name = "x", columnList = "a"),
    @Index(name = "y", columnList = "b")
})
public abstract class B<T> extends Base<T>
    implements Runnable, Comparable<B<T>> {

    private static final Map<String, String> MAP = Map.of(
        "a", "b",
        "c", "d"
    );
    private static final String LONG = "abc"
        + "def"
        + "ghi";
    @Autowired
    private Service service;
    @Value("${x}") private String value;
    private final Runnable task = () -> {
        service.run();
    };
    private final Supplier<String> sup = () ->
        "x";
    int a = 1, b, c[] = {1, 2};

    @Bean
    public SecurityFilterChain chain(HttpSecurity http) throws Exception {
        http
            .csrf(csrf -> csrf.disable())
            .authorizeHttpRequests(auth -> auth
                .requestMatchers("/a", "/b").permitAll()
                .anyRequest().authenticated()
            )
            .sessionManagement(s -> {
                s.policy(STATELESS);
            });
        return http.build();
    }

    protected abstract void doIt(
        String a,
        int b
    );

    public ResponseEntity<List<String>> get(
        @PathVariable("id") final Long id,
        @RequestParam(required = false) String q
    ) {
        if (id == null
            || q == null
            && value.isEmpty()) {
            throw new IllegalArgumentException(
                "id " + id + " q " + q
            );
        }
        var result = switch (q) {
            case "a", "b" -> "c";
            case "c" -> {
                if (id > 3) {
                    yield "d";
                }
                yield "e";
            }
            default -> service.find(
                id,
                q
            );
        };
        String t = id > 3
            ? "a"
            : "b";
        return ResponseEntity.ok(switch (result) {
            case "x" -> List.of(1);
            default -> List.of();
        });
    }

    public String render(Shape shape) {
        return switch (shape) {
            case Circle(Point(var x, var y), double r)
                when r > 0 -> "c" + x;
            case Square(var side) when side > 0 && side < 10 ->
                "s" + side;
            case Shape s -> {
                try {
                    yield s.call();
                } catch (RuntimeException e) {
                    yield null;
                }
            }
        };
    }

    public void test() {
        assertThatThrownBy(() -> service.find(1L, "x"))
            .isInstanceOf(IllegalStateException.class)
            .hasMessage("""
                No %s
                """.formatted("x"));
        List<Integer> xs = List.of(1, 2, 3).stream().map(x -> x * 2).toList();
        String sql = """
            select *
              from t
            """;
        repo.query(sql, """
            a
            """, 1);
        new Thread(new Runnable() {
            @Override
            public void run() {
                service.run();
            }
        }).start();
        List<String> l = new ArrayList<>() {{
            add("a");
            add("b");
        }};
        CompletableFuture.supplyAsync(() -> {
            return 1;
        }, pool).thenApply(v -> v + 1)
            .join();
        int[][] g = new int[][] {
            {1, 2},
            {3, 4}
        };
        for (int i = 0;
            i < 3;
            i++) {
            service.run();
        }
        if (a > 1) service.run();
        else service.stop();
        for (String s : l) service.run();
        while (a < 3) a++;
        label: while (true) {
            break label;
        }
        ;
        {
            int z = -a + +b - ~a;
            z = (int) 3L + (z++) - --z;
        }
        class Local {
            int q;
        }
        record Rec(int x, int y) {}
        enum E { A, B; }
        interface I { void a(); }
        this.<String>foo().bar();
        Function<String, Integer> f = Integer::parseInt;
        IntFunction<int[]> h = int[]::new;
        Object o = B.super.toString();
        var in = outer.new Inner(1);
        switch (a) {
            case 1 -> { service.run(); }
            case 2 -> service.stop();
            default -> { }
        }
        switch (a) {
            case 1: service.run(); break;
            default: break;
        }
        try { service.run(); } catch (Exception e) { }
        if (a == 1) { return; }
        Runnable rr = () -> { };
        lock.lock();
        try {
            a++;
        } finally {
            lock.unlock();
        }
    }

    @Override public int compareTo(B<T> o) { return 0; }

    @Test
    @DisplayName("x")
    void t() {}

    int getA() { return a; }
}
