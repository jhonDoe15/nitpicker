package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public final class Https {
    private static final HttpClient CLIENT = HttpClient.newHttpClient();
    private static HttpClient lazy;

    private Https() {}

    public static void post(HttpRequest request) throws Exception {
        CLIENT.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void viaHelper(HttpRequest request) throws Exception {
        post(request);
    }

    public static void viaAccessor(HttpRequest request) throws Exception {
        lazy().send(request, HttpResponse.BodyHandlers.discarding());
    }

    private static HttpClient lazy() {
        if (lazy == null) {
            lazy = HttpClient.newHttpClient();
        }
        return lazy;
    }

    public static void fresh(HttpRequest request) throws Exception {
        HttpClient.newHttpClient().send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void passed(HttpClient client, HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void handsOver(HttpRequest request) throws Exception {
        passed(HttpClient.newHttpClient(), request);
    }

    public static String join(String host, String path) {
        return host + path;
    }
}
