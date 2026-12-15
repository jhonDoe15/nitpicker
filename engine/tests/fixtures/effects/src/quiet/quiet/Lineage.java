package quiet;

import java.util.concurrent.CompletableFuture;

/**
 * Compiled with `--release 8`, where a call of a private method on another instance of the class is an
 * `invokespecial`, as a call on `this` is: the wait on the parent's async method is not a call to itself.
 */
public class Lineage {
    private Lineage parent;

    private CompletableFuture<String> traceAsync(String id) {
        return CompletableFuture.completedFuture(id);
    }

    public String trace(String id) {
        return parent.traceAsync(id).join();
    }
}
