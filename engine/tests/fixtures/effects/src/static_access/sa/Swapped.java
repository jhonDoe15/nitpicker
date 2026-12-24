package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

/** Clients callers replace through a private helper of a public setter, and through one the helper hands on to. */
public final class Swapped {
    private static HttpClient client = HttpClient.newHttpClient();
    private static HttpClient second = HttpClient.newHttpClient();

    private Swapped() {}

    public static void use(long timeout, HttpClient replacement) {
        store(timeout, replacement);
    }

    private static void store(long timeout, HttpClient replacement) {
        if (timeout > 0) {
            client = replacement;
        }
    }

    public void useSecond(HttpClient replacement) {
        check(replacement);
    }

    private void check(HttpClient replacement) {
        storeSecond(replacement, "second");
    }

    private static void storeSecond(HttpClient replacement, String name) {
        second = replacement;
    }

    public static void throughHelper(HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void throughSecondHelper(HttpRequest request) throws Exception {
        second.send(request, HttpResponse.BodyHandlers.discarding());
    }
}
