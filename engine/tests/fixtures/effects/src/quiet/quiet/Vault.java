package quiet;

import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * Waiting on an `...Async` method is fine where the waiting method is the blocking twin, or the async method fans out
 * and no subclass can replace it.
 */
public final class Vault {
    private final List<Keeper> keepers;

    public Vault(List<Keeper> keepers) {
        this.keepers = keepers;
    }

    public CompletableFuture<String> secretAsync(String id) {
        List<CompletableFuture<String>> parts = keepers.stream().map(keeper -> keeper.partAsync(id)).toList();
        return CompletableFuture.allOf(parts.toArray(new CompletableFuture[0])).thenApply(done -> join(parts));
    }

    public String secret(String id) {
        return secretAsync(id).join();
    }

    public String secretElsewhere(String id) {
        return secretAsync(id).join();
    }

    public String part(Keeper keeper, String id) {
        return keeper.partAsync(id).join();
    }

    private static String join(List<CompletableFuture<String>> parts) {
        StringBuilder all = new StringBuilder();
        parts.forEach(part -> all.append(part.join()));
        return all.toString();
    }

    /** A keeper of one part of a secret, with a blocking and an async way to ask for it. */
    public interface Keeper {
        String part(String id);

        CompletableFuture<String> partAsync(String id);
    }

    /** The same fan-out in a class a subclass may extend: the body that runs is not known. */
    public static class Open {
        private final List<Keeper> keepers;

        public Open(List<Keeper> keepers) {
            this.keepers = keepers;
        }

        public CompletableFuture<String> secretAsync(String id) {
            List<CompletableFuture<String>> parts = keepers.stream().map(keeper -> keeper.partAsync(id)).toList();
            return CompletableFuture.allOf(parts.toArray(new CompletableFuture[0])).thenApply(done -> join(parts));
        }

        public String secret(String id) {
            return secretAsync(id).join();
        }
    }

    /** Waits on another type's async method; it is not that method's twin. */
    public static class Teller {
        public String secret(Open open, String id) {
            return open.secretAsync(id).join();
        }
    }
}
