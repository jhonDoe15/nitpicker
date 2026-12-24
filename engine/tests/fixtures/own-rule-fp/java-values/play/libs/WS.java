package play.libs;

import java.util.concurrent.Future;

public class WS {
    public static Request url(String url) {
        return null;
    }

    public interface Request {
        Request timeout(String limit);

        Request setTimeout(int millis);

        Future<Object> getAsync();

        Future<Object> postAsync();
    }
}
