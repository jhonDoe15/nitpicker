package servers;

import okhttp3.mockwebserver.MockWebServer;
import org.junit.jupiter.api.Test;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.WebApplicationType;

class ServletApplicationTest {
    private Object context;

    @Test
    void a() {
        SpringApplication app = new SpringApplication(Config.class);
        app.setWebApplicationType(WebApplicationType.SERVLET);
        this.context = app.run();
    }

    @Test
    void b() {
        SpringApplication app = new SpringApplication(Config.class);
        app.setWebApplicationType(WebApplicationType.SERVLET);
        this.context = app.run();
    }

    @Test
    void c() {
        MockWebServer server = new MockWebServer();
        server.start();
    }

    @Test
    void d() {
        MockWebServer server = new MockWebServer();
        server.start();
    }

    static class Config {
    }
}
