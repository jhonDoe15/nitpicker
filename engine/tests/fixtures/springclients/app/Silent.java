package app;

import org.springframework.context.annotation.Bean;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestClient;
import org.springframework.web.client.RestTemplate;

@Service
public class Silent {
    private static final RestClient SHARED = RestClient.builder().requestFactory(Timeouts.FACTORY).build();
    private final RestClient billing;
    private final RestClient plain = RestClient.create("https://example.org");

    Silent(RestClient.Builder builder) {
        this.billing = builder.build();
        RestClient.builder().build();
    }

    RestClient perCall() {
        return RestClient.builder().requestFactory(Timeouts.FACTORY).build();
    }

    record Job(String url) {
        RestTemplate client() {
            return new RestTemplate(Timeouts.FACTORY);
        }
    }

    @Bean
    RestClient.Builder restClientBuilder() {
        return RestClient.builder().requestFactory(Timeouts.FACTORY);
    }
}
