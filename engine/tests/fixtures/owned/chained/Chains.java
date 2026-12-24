package chained;

import java.net.http.HttpClient;
import org.springframework.stereotype.Service;

class BaseTool {
    private final HttpClient http = HttpClient.newHttpClient();

    String get(String url) { return http + url; }
}

class NamedTool extends BaseTool {
}

class EitherTool {
    private final HttpClient http;

    EitherTool() { this(HttpClient.newHttpClient()); }

    EitherTool(HttpClient http) { this.http = http; }

    String get(String url) { return http + url; }
}

class LazyTool {
    private HttpClient http;

    LazyTool(String url) {
        if (url.isEmpty()) {
            http = HttpClient.newHttpClient();
        }
    }
}

class SelfMade {
    private final SelfMade next = new SelfMade();
}

@Service
class Inherited {
    private final NamedTool tool = new NamedTool();
}

@Service
class Replaceable {
    private final EitherTool tool = new EitherTool();
    private final LazyTool lazy = new LazyTool("");
    private final SelfMade self = new SelfMade();
}
