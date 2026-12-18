package quiet;

import com.google.common.base.Supplier;
import com.google.common.base.Suppliers;
import java.util.concurrent.TimeUnit;
import org.springframework.web.client.RestOperations;

/**
 * A synchronized loader that only a memoizing supplier runs holds back no other caller while it makes a remote call.
 * It still does when the class has another synchronized member, or when other code calls the loader itself.
 */
public class Loaders {
    static class Memo {
        private final RestOperations rest;
        private final Supplier<String> config;

        Memo(RestOperations rest) {
            this.rest = rest;
            this.config = Suppliers.memoizeWithExpiration(this::load, 5, TimeUnit.MINUTES);
        }

        private synchronized String load() {
            return rest.getForObject("/config", String.class);
        }

        String config() {
            return config.get();
        }
    }

    static class Wrapped {
        private final RestOperations rest;
        private final Supplier<String> config;

        Wrapped(RestOperations rest) {
            this.rest = rest;
            this.config = Suppliers.memoize(() -> load());
        }

        private synchronized String load() {
            return rest.getForObject("/config", String.class);
        }

        String config() {
            return config.get();
        }
    }

    static class Shared {
        private final RestOperations rest;
        private final Supplier<String> config;
        private int reads;

        Shared(RestOperations rest) {
            this.rest = rest;
            this.config = Suppliers.memoize(this::load);
        }

        private synchronized String load() {
            return rest.getForObject("/config", String.class);
        }

        synchronized int reads() {
            return reads++;
        }

        String config() {
            return config.get();
        }
    }

    static class Direct {
        private final RestOperations rest;
        private final Supplier<String> config;

        Direct(RestOperations rest) {
            this.rest = rest;
            this.config = Suppliers.memoize(this::load);
        }

        private synchronized String load() {
            return rest.getForObject("/config", String.class);
        }

        String fresh() {
            return load();
        }
    }

    static class Blocked {
        private final RestOperations rest;
        private final Supplier<String> config;
        private int reads;

        Blocked(RestOperations rest) {
            this.rest = rest;
            this.config = Suppliers.memoize(this::load);
        }

        private synchronized String load() {
            return rest.getForObject("/config", String.class);
        }

        int reads() {
            synchronized (this) {
                return reads++;
            }
        }
    }
}
