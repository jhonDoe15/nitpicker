package wrapped;

import java.net.http.HttpClient;
import okhttp3.OkHttpClient;

class QueryClient {
    private final OkHttpClient http;
    private final String url;

    QueryClient(String url) {
        this.url = url;
        this.http = new OkHttpClient.Builder().build();
    }

    static QueryClient create(String url) { return new QueryClient(url); }

    String query(String text) { return http + url + text; }
}

class HttpTool {
    private HttpClient http;

    HttpTool() { init(); }

    private void init() { this.http = HttpClient.newHttpClient(); }

    String get(String url) { return http + url; }
}

class AlertSender {
    private final QueryClient queries = new QueryClient("https://alerts.example.com");

    String send(String text) { return queries.query(text); }
}

interface RateSource {
    String rate(String currency);
}

class HttpRateSource implements RateSource {
    private final HttpClient http = HttpClient.newHttpClient();

    @Override
    public String rate(String currency) { return http + currency; }
}

class OpenTool {
    private final HttpClient http;

    OpenTool(HttpClient http) { this.http = http; }

    String get(String url) { return http + url; }
}

class TextTool {
    private int calls;

    String upper(String text) { calls++; return text.toUpperCase(java.util.Locale.ROOT); }
}

class RequestText {
    static String accept() { return HttpClient.Version.HTTP_2.name(); }

    String line(HttpClient client) { return client.toString(); }
}
