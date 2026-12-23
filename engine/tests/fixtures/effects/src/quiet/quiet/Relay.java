package quiet;

import java.util.List;
import software.amazon.awssdk.core.SdkClient;

/** A client's own private helper is remote only when its body is. */
public class Relay implements SdkClient {
    private final SdkClient upstream;

    public Relay(SdkClient upstream) {
        this.upstream = upstream;
    }

    @Override
    public String serviceName() {
        return "relay";
    }

    @Override
    public String send(String body) {
        return upstream.send(body);
    }

    public int measure(List<String> parts) {
        int big = 0;
        for (String part : parts) {
            if (tooBig(part)) {
                big++;
            }
        }
        return big;
    }

    public void forward(List<String> parts) {
        for (String part : parts) {
            push(part);
        }
    }

    public void sendEach(List<String> parts) {
        for (String part : parts) {
            upstream.send(part);
        }
    }

    public final String unary(String part) {
        return software.amazon.awssdk.core.Calls.unary(part);
    }

    public void unaryEach(List<String> parts) {
        for (String part : parts) {
            unary(part);
        }
    }

    private boolean tooBig(String part) {
        return part.length() > 100;
    }

    private void push(String part) {
        upstream.send(part);
    }
}
