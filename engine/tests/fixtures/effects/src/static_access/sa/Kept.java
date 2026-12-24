package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

/** A client a private helper stores, always one the class makes itself: the caller only hands over another argument. */
public final class Kept {
    private static HttpClient client = HttpClient.newHttpClient();

    private Kept() {}

    public static void renew(HttpClient unused, String name) {
        store(HttpClient.newHttpClient(), name);
    }

    private static void store(HttpClient replacement, String name) {
        client = replacement;
    }

    public static void post(HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }
}
