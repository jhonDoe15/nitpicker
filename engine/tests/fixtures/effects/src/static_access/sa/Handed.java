package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public final class Handed {
    public interface Sender {
        void send(HttpClient client, HttpRequest request) throws Exception;
    }

    public static final Sender SENDER = (client, request) -> client.send(request, HttpResponse.BodyHandlers.discarding());
    private static final HttpClient FALLBACK = HttpClient.newHttpClient();
    private static final Handed WRAPPER = new Handed();

    private HttpClient wrapped;

    private Handed on(HttpClient client) {
        Handed handed = new Handed();
        handed.wrapped = client;
        return handed;
    }

    private void send(HttpRequest request) throws Exception {
        wrapped.send(request, HttpResponse.BodyHandlers.discarding());
    }

    public static void stored(Store store) throws Exception {
        Ops.OP.run(store);
    }

    public static void throughEnum(HttpClient client, HttpRequest request) throws Exception {
        Channel.WEB.deliver(client, request);
    }

    public static void wrapping(HttpClient client, HttpRequest request) throws Exception {
        WRAPPER.on(client).send(request);
    }

    public static void orElse(HttpClient client, HttpRequest request) throws Exception {
        (client != null ? client : FALLBACK).send(request, HttpResponse.BodyHandlers.discarding());
    }
}
