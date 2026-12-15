package p;

import java.util.concurrent.CompletableFuture;

/** A request builder whose timeout completes the future it returns. */
public interface Requests {
    Requests url(String url);

    Requests timeout(String limit);

    Promise<String> getAsync();

    CompletableFuture<String> sendAsync();
}
