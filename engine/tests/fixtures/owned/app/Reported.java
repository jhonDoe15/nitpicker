package app;

import java.net.http.HttpClient;
import javax.annotation.PostConstruct;
import okhttp3.OkHttpClient;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;

@Service
public class Reported {
    private final OkHttpClient field = new OkHttpClient();
    private final HttpClient http;
    private OkHttpClient late;

    Reported() {
        this.http = HttpClient.newBuilder().build();
    }

    @PostConstruct
    void start() {
        late = new OkHttpClient.Builder().followRedirects(false).build();
    }
}

@Component
class ThroughHelper {
    private final HttpClient http;

    ThroughHelper() {
        this.http = Clients.create();
    }
}
