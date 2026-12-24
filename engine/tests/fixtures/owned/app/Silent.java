package app;

import java.net.http.HttpClient;
import okhttp3.OkHttpClient;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;

@Service
public class Silent {
    private static final HttpClient SHARED = HttpClient.newHttpClient();
    private final HttpClient http;
    private final OkHttpClient derived;

    Silent() {
        this(HttpClient.newHttpClient(), new OkHttpClient.Builder());
    }

    Silent(HttpClient http, OkHttpClient.Builder builder) {
        this.http = http;
        this.derived = builder.build();
    }

    void send() {
        HttpClient once = HttpClient.newHttpClient();
    }
}

@Component
class HttpClientFactory {
    private final HttpClient http = HttpClient.newHttpClient();
}

@Component
class Defaulted {
    private HttpClient http = HttpClient.newHttpClient();

    void setHttpClient(HttpClient other) {
        this.http = other;
    }
}

@Component
class PluginHttpClient {
    private final HttpClient http = HttpClient.newHttpClient();
}

@Component
class Optional {
    @Autowired(required = false)
    private HttpClient injected = HttpClient.newHttpClient();

    private HttpClient lazy;
    private final HttpClient shared = Registry.shared();

    Optional() {
        if (lazy == null) {
            lazy = HttpClient.newHttpClient();
        }
    }
}

@Component
class Pooled extends AbstractFactoryBean<HttpClient> {
    private final HttpClient http = HttpClient.newHttpClient();
}

@Component
class ClientProvider {
    private final HttpClient http = HttpClient.newHttpClient();

    HttpClient get() {
        return http;
    }
}

@org.osgi.service.component.annotations.Component
class OtherFramework {
    private final HttpClient http = HttpClient.newHttpClient();
}

@Configuration
class Beans {
    @Bean
    HttpClient httpClient() {
        return HttpClient.newHttpClient();
    }
}

class Unmanaged {
    private final HttpClient http = HttpClient.newHttpClient();
}
