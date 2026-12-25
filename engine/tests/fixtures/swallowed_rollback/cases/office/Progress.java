package office;

import org.springframework.stereotype.Component;
import org.springframework.web.client.RestTemplate;

/** Reports progress to another service, outside of any transaction. */
@Component
public class Progress {
    private final RestTemplate http;

    public Progress(RestTemplate http) {
        this.http = http;
    }

    public void send(int percent) {
        http.postForLocation("http://localhost:1/progress", percent);
    }
}
