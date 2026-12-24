package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public final class Cycle {
    private static final HttpClient CLIENT = HttpClient.newHttpClient();

    private Cycle() {}

    public static void first(HttpRequest request, int left) throws Exception {
        second(request, left);
        CLIENT.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void second(HttpRequest request, int left) throws Exception {
        if (left > 0) {
            first(request, left - 1);
        }
    }
}
