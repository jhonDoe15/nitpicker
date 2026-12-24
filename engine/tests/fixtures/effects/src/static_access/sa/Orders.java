package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class Orders {
    private static final HttpClient OWN = HttpClient.newHttpClient();
    private final HttpClient injected;

    public Orders(HttpClient injected) {
        this.injected = injected;
    }

    void singleton(HttpRequest request) throws Exception {
        Gateway.getInstance().send(request);
    }

    void staticClient(HttpRequest request) throws Exception {
        Https.post(request);
    }

    void throughHelper(HttpRequest request) throws Exception {
        Https.viaHelper(request);
    }

    void throughAccessor(HttpRequest request) throws Exception {
        Https.viaAccessor(request);
    }

    void staticConnection() throws Exception {
        Rows.clear();
    }

    void staticInterface() throws Exception {
        Stores.get().wipe();
    }

    void inLambda(List<HttpRequest> requests) {
        requests.forEach(request -> {
            try {
                Https.post(request);
            } catch (Exception failure) {
                throw new IllegalStateException(failure);
            }
        });
    }

    void freshClient(HttpRequest request) throws Exception {
        Https.fresh(request);
    }

    void passedClient(HttpRequest request) throws Exception {
        Https.passed(injected, request);
        Https.handsOver(request);
        Channel.WEB.deliver(injected, request);
    }

    void ownClient(HttpRequest request) throws Exception {
        Https.passed(OWN, request);
    }

    String pure() {
        return Https.join("a", "b");
    }

    static void outsideTheContainer(HttpRequest request) throws Exception {
        Https.post(request);
    }
}
