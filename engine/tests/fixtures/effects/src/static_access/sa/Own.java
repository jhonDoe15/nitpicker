package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class Own extends Base {
    private static final HttpClient CLIENT = HttpClient.newHttpClient();

    void ownField(HttpRequest request) throws Exception {
        CLIENT.send(request, HttpResponse.BodyHandlers.discarding());
    }

    void inheritedField(HttpRequest request) throws Exception {
        SHARED.send(request, HttpResponse.BodyHandlers.discarding());
    }

    void nestedHolder(HttpRequest request) throws Exception {
        Holder.post(request);
    }

    static Runnable staticLambda(List<HttpRequest> requests) {
        return () -> requests.forEach(request -> {
            try {
                Https.post(request);
            } catch (Exception failure) {
                throw new IllegalStateException(failure);
            }
        });
    }

    void looped(Chain start, HttpRequest request, int[] turns) throws Exception {
        Chain chain = start;
        for (int turn : turns) {
            switch (turn) {
                case 0 -> chain = chain.next();
                case 1 -> chain = chain.next();
                case 2 -> chain = chain.next();
                case 3 -> chain = chain.next();
                case 4 -> chain = chain.next();
                case 5 -> chain = chain.next();
                case 6 -> chain = chain.next();
                case 7 -> chain = chain.next();
                default -> chain = chain.next();
            }
        }
        chain.send(request);
    }

    static final class Holder {
        static void post(HttpRequest request) throws Exception {
            CLIENT.send(request, HttpResponse.BodyHandlers.discarding());
        }
    }
}
