package app;

import org.springframework.context.annotation.Bean;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestClient;
import org.springframework.web.client.RestTemplate;

@Service
public class Silent {
    private final RestClient billing;
    private final RestClient over;

    Silent(RestClient.Builder builder, RestTemplate template) {
        this.billing = builder.build();
        this.over = RestClient.create(template);
    }

    static RestClient forTools() {
        return RestClient.create("https://example.org");
    }

    @Bean
    RestClient.Builder restClientBuilder() {
        return RestClient.builder();
    }
}
