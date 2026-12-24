package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class Gateway {
    private static final Gateway INSTANCE = new Gateway();
    private final HttpClient client = HttpClient.newHttpClient();

    public static Gateway getInstance() {
        return INSTANCE;
    }

    public void send(HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }
}
