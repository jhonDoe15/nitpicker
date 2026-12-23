package app;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.web.client.RestClient;
import org.springframework.web.client.RestTemplate;

@Configuration
public class Reported {
    private final RestClient billing = RestClient.builder().requestFactory(Timeouts.FACTORY).build();

    @Bean
    RestTemplate template() {
        return new RestTemplate(Timeouts.FACTORY);
    }

    Reported() {
        RestClient.builder().baseUrl("https://shipping.example.org").requestFactory(Timeouts.FACTORY).build();
    }
}
