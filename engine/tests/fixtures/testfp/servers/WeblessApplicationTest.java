package servers;

import org.junit.jupiter.api.Test;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.WebApplicationType;
import org.springframework.boot.builder.SpringApplicationBuilder;

class WeblessApplicationTest {
    private Object context;

    @Test
    void a() {
        SpringApplication app = new SpringApplication(Config.class);
        app.setWebApplicationType(WebApplicationType.NONE);
        this.context = app.run();
    }

    @Test
    void b() {
        SpringApplication app = new SpringApplication(Config.class);
        app.setWebApplicationType(WebApplicationType.NONE);
        this.context = app.run();
    }

    @Test
    void c() {
        this.context = new SpringApplicationBuilder(Config.class).properties("spring.main.web-application-type=none").run();
    }

    @Test
    void d() {
        this.context = new SpringApplicationBuilder(Config.class).properties("spring.main.web-application-type=none").run();
    }

    static class Config {
    }
}
