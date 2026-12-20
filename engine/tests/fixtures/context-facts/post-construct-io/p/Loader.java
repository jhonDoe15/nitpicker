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
