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

    public CompletableFuture<String> noticeAsync(String id) {
        keepers.forEach(keeper -> keeper.partAsync(id));
        return keepers.get(0).partAsync(id);
    }

    public String notice(String id) {
        return keepers.get(0).part(id);
    }

    public CompletableFuture<String> retriedAsync(String id) {
        CompletableFuture<String> first = keepers.get(0).partAsync(id);
        for (int round = 1; round < keepers.size(); round++) {
            Keeper next = keepers.get(round);
            first = first.exceptionallyCompose(failure -> next.partAsync(id));
        }
        return first;
    }

    public String retried(String id) {
        return keepers.get(0).part(id);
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

    /** Waits on the parent's async method: the parent's blocking twin is another body, so it could call that. */
    public static class Hasty extends Open {
        public Hasty(List<Keeper> keepers) {
            super(keepers);
        }

        @Override
        public String secret(String id) {
            return super.secretAsync(id).join();
        }
    }

    /** Waits on another type's async method; it is not that method's twin. */
    public static class Teller {
        public String secret(Open open, String id) {
            return open.secretAsync(id).join();
        }

        public String notice(Vault vault, String id) {
            return vault.noticeAsync(id).join();
        }

        public String retried(Vault vault, String id) {
            return vault.retriedAsync(id).join();
        }
    }

    /** A keeper that passes calls on to another: its blocking twin waits on the other keeper's async call. */
    public static final class Relay implements Keeper {
        private final Keeper next;

        public Relay(Keeper next) {
            this.next = next;
        }

        @Override
        public String part(String id) {
            return next.partAsync(id).join();
        }

        @Override
        public CompletableFuture<String> partAsync(String id) {
            return next.partAsync(id);
        }
    }
}
