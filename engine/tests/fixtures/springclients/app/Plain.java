package app;

import org.springframework.web.client.RestClient;

public class Plain {
    RestClient client() {
        return RestClient.create("https://example.org");
    }
}
