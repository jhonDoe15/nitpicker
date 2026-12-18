package p;

import java.net.http.HttpClient;
import java.util.concurrent.Executor;
import javax.annotation.PostConstruct;
import org.springframework.jdbc.core.JdbcOperations;
import org.springframework.stereotype.Component;
import org.springframework.web.reactive.function.client.WebClient;

@Component
class Startup {
    private final JdbcOperations jdbc;
    private final Executor executor;
    private WebClient client;
    private HttpClient http;

    Startup(JdbcOperations jdbc, Executor executor) {
        this.jdbc = jdbc;
        this.executor = executor;
    }

    @PostConstruct
    void init() {
        client = WebClient.builder().baseUrl("http://localhost").build();
        http = HttpClient.newBuilder().build();
        client.get();
        warm();
        executor.execute(() -> jdbc.execute("select 1"));
    }

    private void warm() {
        jdbc.execute("select 1");
    }

    void later() {
        jdbc.execute("select 2");
    }
}
