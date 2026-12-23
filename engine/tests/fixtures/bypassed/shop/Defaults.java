package shop;

import com.fasterxml.jackson.databind.ObjectMapper;
import java.net.http.HttpClient;
import java.security.SecureRandom;
import java.time.Clock;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import org.springframework.web.client.RestTemplate;

public class Defaults {
    private final Executor io;
    private final Random simulation;
    private final ObjectMapper yamlMapper;
    private final RestTemplate rest;
    private Clock clock;
    private HttpClient http;

    public Defaults(int threads, Random simulation, ObjectMapper yamlMapper, RestTemplate rest, Clock clock, HttpClient http) {
        this.io = Executors.newFixedThreadPool(threads);
        this.simulation = simulation;
        this.yamlMapper = yamlMapper;
        this.rest = rest;
        this.clock = clock;
        this.http = http;
    }

    void cpu() {
        CompletableFuture.runAsync(() -> {});
    }

    byte[] token() {
        byte[] bytes = new byte[16];
        new SecureRandom().nextBytes(bytes);
        return bytes;
    }

    Object json(String text) throws Exception {
        return new ObjectMapper().readTree(text);
    }

    RestTemplate lenient() {
        RestTemplate own = new RestTemplate();
        own.setErrorHandler(null);
        return own;
    }

    long stamp() {
        if (clock != null) {
            return clock.millis();
        }
        return System.currentTimeMillis();
    }

    HttpClient newIsolatedClient() {
        return HttpClient.newHttpClient();
    }
}
