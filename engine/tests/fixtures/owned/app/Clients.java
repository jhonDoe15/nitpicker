package app;

import java.net.http.HttpClient;

final class Clients {
    static HttpClient create() {
        return HttpClient.newBuilder().build();
    }
}
