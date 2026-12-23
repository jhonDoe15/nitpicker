package app;

import io.micrometer.observation.ObservationRegistry;
import org.springframework.stereotype.Component;
import org.springframework.web.client.RestTemplate;

@Component
public class Handled {
    RestTemplate client(ObservationRegistry registry) {
        RestTemplate template = new RestTemplate();
        template.setObservationRegistry(registry);
        return template;
    }
}
