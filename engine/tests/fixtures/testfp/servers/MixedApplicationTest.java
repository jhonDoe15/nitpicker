package servers;

import org.junit.jupiter.api.Test;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.WebApplicationType;

class MixedApplicationTest {
    @Test
    void webless() {
        SpringApplication app = new SpringApplication(Config.class);
        app.setWebApplicationType(WebApplicationType.NONE);
        app.run();
    }

    @Test
    void serverA() {
        new SpringApplication(Config.class).run();
    }

    @Test
    void serverB() {
        new SpringApplication(Config.class).run();
    }

    static class Config {
    }
}
