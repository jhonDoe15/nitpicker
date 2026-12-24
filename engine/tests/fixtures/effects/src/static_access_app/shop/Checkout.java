package shop;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import org.springframework.stereotype.Service;
import sa.Gateway;
import sa.Https;
import sa.Seam;

@Service
public class Checkout {
    private final HttpClient client;

    Checkout(HttpClient client) {
        this.client = client;
    }

    void staticClient(HttpRequest request) throws Exception {
        Https.post(request);
    }

    void singleton(HttpRequest request) throws Exception {
        Gateway.getInstance().send(request);
    }

    void handed(HttpRequest request) throws Exception {
        Https.passed(client, request);
        Seam.settable(request);
    }
}
