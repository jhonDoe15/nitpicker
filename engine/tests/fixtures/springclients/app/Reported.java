package app;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.web.client.RestClient;
import org.springframework.web.client.RestTemplate;

@Configuration
public class Reported {
    private final RestClient billing = RestClient.create("https://billing.example.org");

    @Bean
    RestTemplate template() {
        return new RestTemplate();
    }

    RestClient shipping() {
        return RestClient.builder().build();
    }
}
