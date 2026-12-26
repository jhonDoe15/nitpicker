package p;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.jdbc.core.JdbcOperations;

class Loader {
    private final JdbcOperations jdbc;

    Loader(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void warm() {
        jdbc.execute("select 1");
    }

    void size() {
        jdbc.execute("select 2");
    }

    void warm(int rows) {
        jdbc.execute("select 4");
    }
}

@Configuration
class LoaderConfig {
    @Bean(initMethod = "warm")
    Loader loader(JdbcOperations jdbc) {
        return new Loader(jdbc);
    }
}

class Other {
    private final JdbcOperations jdbc;

    Other(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void warm() {
        jdbc.execute("select 3");
    }
}

@Configuration
class ServerConfig {
    @Bean(initMethod = "init")
    Server server(JdbcOperations jdbc) {
        return new Server(new Cache(jdbc));
    }
}

class Server {
    Server(Cache cache) {
    }
}

class Cache {
    private final JdbcOperations jdbc;

    Cache(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void init() {
        jdbc.execute("select 5");
    }
}

@Configuration
class PoolConfig {
    @Bean(initMethod = "warm")
    Pool pool(JdbcOperations jdbc) {
        Pool pool = new Pool(jdbc);
        return pool;
    }
}

class Pool {
    private final JdbcOperations jdbc;

    Pool(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void warm() {
        jdbc.execute("select 6");
    }
}

class Holder {
    @Bean(initMethod = "init")
    Item item() {
        return new Item();
    }

    static class Item {
        private final JdbcOperations jdbc = null;

        void init() {
            jdbc.execute("select 7");
        }
    }
}

class Elsewhere {
    static class Item {
        private final JdbcOperations jdbc = null;

        void init() {
            jdbc.execute("select 8");
        }
    }
}

class Ternary {
    @Bean(initMethod = "init")
    Object pick(JdbcOperations jdbc, boolean on) {
        return on ? (Object) new Tern(jdbc) : null;
    }
}

class Tern {
    private final JdbcOperations jdbc = null;

    void init() {
        jdbc.execute("select 9");
    }
}

class Chained {
    @Bean(initMethod = "init")
    Object chained(JdbcOperations jdbc, boolean on) {
        Object first = on ? new Far(jdbc) : null;
        Object second;
        second = (Object) first;
        first = second;
        return second;
    }

    @Bean(initMethod = "init")
    Object unrelated(JdbcOperations jdbc) {
        Object kept = new Near(jdbc);
        Object bean = kept;
        bean = new Object();
        return bean;
    }

    @Bean(initMethod = "init")
    Object scoped(JdbcOperations jdbc) {
        {
            Object held = new Near(jdbc);
        }
        Object bean;
        {
            Object held = new Object();
            bean = held;
        }
        return bean;
    }

    @Bean(initMethod = "init")
    Object supplied(JdbcOperations jdbc) {
        Object kept = new Near(jdbc);
        java.util.function.Supplier<Object> held = () -> {
            return kept;
        };
        return held;
    }

    @Bean(initMethod = "init")
    Object chosen(JdbcOperations jdbc, boolean on) {
        Object bean = new Maybe(jdbc);
        if (on) {
            bean = new Object();
        }
        return bean;
    }

    void local() {
        class Maybe {
        }
    }
}

class Far {
    private final JdbcOperations jdbc;

    Far(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void init() {
        jdbc.execute("select 10");
    }
}

class Near {
    private final JdbcOperations jdbc;

    Near(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void init() {
        jdbc.execute("select 11");
    }
}

class Qualified {
    @Bean(initMethod = "init")
    Object nested(JdbcOperations jdbc) {
        return new Outer.Middle.Inner(jdbc);
    }

    static class Inner {
        private final JdbcOperations jdbc = null;

        void init() {
            jdbc.execute("select 12");
        }
    }
}

class Outer {
    static class Middle {
        static class Inner {
            private final JdbcOperations jdbc;

            Inner(JdbcOperations jdbc) {
                this.jdbc = jdbc;
            }

            void init() {
                jdbc.execute("select 13");
            }
        }
    }

    static class Inner {
        private final JdbcOperations jdbc = null;

        void init() {
            jdbc.execute("select 14");
        }
    }
}

class Shadowed {
    @Bean(initMethod = "init")
    Tern own() {
        return new Tern();
    }

    @Bean(initMethod = "init")
    Object foreign() {
        return new other.lib.Lone();
    }

    static class Tern {
    }
}

class Lone {
    private final JdbcOperations jdbc = null;

    void init() {
        jdbc.execute("select 15");
    }
}

class Written {
    @Bean(initMethod = "init")
    Object own(JdbcOperations jdbc) {
        return new p.Full(jdbc);
    }
}

class Full {
    private final JdbcOperations jdbc;

    Full(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void init() {
        jdbc.execute("select 16");
    }
}

class Maybe {
    private final JdbcOperations jdbc;

    Maybe(JdbcOperations jdbc) {
        this.jdbc = jdbc;
    }

    void init() {
        jdbc.execute("select 17");
    }
}
