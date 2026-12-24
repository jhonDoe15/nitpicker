package sa;

import java.net.http.HttpRequest;

@Facade
public class Composed {
    void send(HttpRequest request) throws Exception {
        Https.post(request);
    }
}
