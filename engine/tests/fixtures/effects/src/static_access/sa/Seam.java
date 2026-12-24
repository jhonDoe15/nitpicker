package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public final class Seam {
    private static HttpClient client = HttpClient.newHttpClient();
    private static final ThreadLocal<HttpClient> CURRENT = new ThreadLocal<>();

    private Seam() {}

    public static void use(HttpClient replacement) {
        client = replacement;
    }

    public static void settable(HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void perThread(HttpRequest request) throws Exception {
        CURRENT.get().send(request, HttpResponse.BodyHandlers.discarding());
    }
}
