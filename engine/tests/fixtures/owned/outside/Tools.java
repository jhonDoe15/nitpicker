package outside;

import com.vendor.Sink;
import java.net.http.HttpClient;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Component;

class Shared {
    HttpClient http;
}

class Overloaded {
    private final HttpClient http;

    private Overloaded(String url) { http = HttpClient.newHttpClient(); }

    private Overloaded(String url, HttpClient given) { http = given; }

    static Overloaded of(String url) { return new Overloaded(url); }

    static Overloaded of(Shared shared) { return new Overloaded("u", shared.http); }
}

class OverloadedHelper {
    private HttpClient http;

    OverloadedHelper(Shared shared) { init(shared); }

    private void init(String url) { http = HttpClient.newHttpClient(); }

    private void init(Shared shared) { http = shared.http; }
}

class Fallback {
    private HttpClient http;

    Fallback(Shared shared) {
        this.http = HttpClient.newHttpClient();
        if (shared.http != null) {
            this.http = shared.http;
        }
    }
}

class Replaced {
    private HttpClient http = HttpClient.newHttpClient();

    Replaced(Shared shared) { this.http = shared.http; }
}

class BelowReplaced extends Replaced {
    BelowReplaced(Shared shared) { super(shared); }
}

class Settable {
    private HttpClient http = HttpClient.newHttpClient();

    void setHttp(HttpClient given) { http = given; }
}

class SinkTool implements Sink {
    private final HttpClient http = HttpClient.newHttpClient();
}

class InBlock {
    private final HttpClient http;

    {
        http = HttpClient.newHttpClient();
    }
}

class Built {
    private final HttpClient http;

    private Built(Builder builder) { this.http = HttpClient.newHttpClient(); }

    static Builder builder() { return new Builder(); }

    static class Builder {
        private HttpClient given;

        Builder url(String url) { return this; }

        Builder client(HttpClient http) { given = http; return this; }

        Built build() { return new Built(this); }
    }
}

@Component
class Wired {
    private final HttpClient http = HttpClient.newHttpClient();

    @Autowired
    private Shared shared;
}
