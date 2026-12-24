package sa;

import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.util.List;
import org.springframework.stereotype.Service;

@Service
public class Orders {
    private static final HttpClient OWN = HttpClient.newHttpClient();
    private final HttpClient injected;

    private final Store rows;

    private final Table table;

    public Orders(HttpClient injected, Store rows, Table table) {
        this.table = table;
        this.rows = rows;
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

    void cycleFirst(HttpRequest request) throws Exception {
        Cycle.first(request, 1);
    }

    void cycleSecond(HttpRequest request) throws Exception {
        Cycle.second(request, 1);
    }

    void handedToStaticHolder(HttpRequest request) throws Exception {
        Handed.SENDER.send(injected, request);
        Ops.OP.run(rows);
        Ops.TABLE.run(table);
        Handed.stored(rows);
        Handed.throughEnum(injected, request);
        Handed.wrapping(injected, request);
        Handed.orElse(injected, request);
    }

    void replaceable(HttpRequest request) throws Exception {
        Seam.settable(request);
        Seam.perThread(request);
        Swapped.throughHelper(request);
        Swapped.throughSecondHelper(request);
    }

    void setOnlyByItself(HttpRequest request) throws Exception {
        Kept.post(request);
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
