package p;

import javax.annotation.PostConstruct;
import org.springframework.beans.factory.InitializingBean;
import org.springframework.stereotype.Service;
import org.springframework.web.reactive.function.client.WebClient;

@Service
class Clients implements InitializingBean {
    private WebClient client;
    private WebClient other;
    private final String base = "http://localhost";

    @PostConstruct
    void init() {
        client = WebClient.builder().baseUrl(base).build();
    }

    @Override
    public void afterPropertiesSet() {
        other = build();
    }

    private WebClient build() {
        return WebClient.create(base);
    }

    String fetch(String path) {
        WebClient once = WebClient.create(base + path);
        return once.toString() + client + other;
    }
}
