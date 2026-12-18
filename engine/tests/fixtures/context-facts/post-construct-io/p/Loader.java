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
