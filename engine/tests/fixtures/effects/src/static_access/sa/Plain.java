package sa;

import java.net.http.HttpRequest;

public class Plain {
    void send(HttpRequest request) throws Exception {
        Https.post(request);
    }
}
