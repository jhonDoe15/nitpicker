package p;

import static p.Knobs.LIMIT;

import java.util.List;
import org.asynchttpclient.BoundRequestBuilder;
import play.mvc.Controller;

public class Rebinds extends Controller {
    private static final int HOLD_MS = 5_000;
    private static final int timeout = 5_000;
    private BoundRequestBuilder request;
    private Promise<String> reply;

    static class Gauges {
        static final int LIMIT = 5_000;
    }

    String fieldReplacedThis(Promise<String> other) throws Exception {
        await(reply);
        this.reply = other;
        return reply.get();
    }

    String laterLocalShadow(Promise<String> other) throws Exception {
        await(reply);
        Promise<String> reply = other;
        return reply.get();
    }

    void foreachShadow(List<Promise<String>> others, List<String> out) throws Exception {
        await(reply);
        for (Promise<String> reply : others) {
            out.add(reply.get());
        }
    }

    void lambdaShadow(List<Promise<String>> others, List<String> out) throws Exception {
        await(reply);
        others.forEach(reply -> {
            try {
                out.add(reply.get());
            } catch (Exception e) {
                out.add(null);
            }
        });
    }

    String replacedElsewhere() throws Exception {
        await(reply);
        return reply.get();
    }

    void swapReply(Promise<String> next) {
        reply = next;
    }

    String staticImported() throws Exception {
        return request.setRequestTimeout(LIMIT).execute().get().getResponseBody();
    }

    class ViaBase extends Knobs {
        String inheritedTimeout() throws Exception {
            return request.setRequestTimeout(HOLD_MS).execute().get().getResponseBody();
        }
    }

    class ViaInterface implements Dials {
        String viaInterface() throws Exception {
            return request.setRequestTimeout(HOLD_MS).execute().get().getResponseBody();
        }
    }

    record Hop(BoundRequestBuilder request, int timeout) {
        String recordTimeout() throws Exception {
            return request.setRequestTimeout(timeout).execute().get().getResponseBody();
        }
    }
}
