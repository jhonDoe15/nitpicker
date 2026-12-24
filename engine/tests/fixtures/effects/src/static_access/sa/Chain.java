package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public final class Chain {
    private final HttpClient client;

    public Chain(HttpClient client) {
        this.client = client;
    }

    public Chain next() {
        return new Chain(client);
    }

    public void send(HttpRequest request) throws Exception {
        client.send(request, HttpResponse.BodyHandlers.discarding());
    }
}
