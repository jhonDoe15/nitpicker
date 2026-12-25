package refs;

import java.util.function.Consumer;
import java.util.function.Function;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.util.ReflectionUtils;
import shop.Catalog;
import shop.InvalidItem;
import shop.Item;

/** What the `catch` calls is a function that comes from a caller, a field or a library. */
@Service
public class Functions {
    private static final Logger LOG = LoggerFactory.getLogger(Functions.class);

    private final Catalog catalog;
    private final Consumer<RuntimeException> first;
    private final Runnable last;

    public Functions(Catalog catalog, Consumer<RuntimeException> first, Runnable last) {
        this.catalog = catalog;
        this.first = first;
        this.last = last;
    }

    @Transactional
    public void referenceToALibrary(Item item) {
        orLibrary(item, ReflectionUtils::rethrowRuntimeException);
    }

    private void orLibrary(Item item, Consumer<RuntimeException> onFailure) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            onFailure.accept(e);
        }
    }

    @Transactional
    public void referenceToALogger(Item item) {
        orLogged(item, this::log);
    }

    private void log(RuntimeException failure) {
        LOG.warn("not valid", failure);
    }

    private void orLogged(Item item, Consumer<RuntimeException> onFailure) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            onFailure.accept(e);
        }
    }

    @Transactional
    public void quietHere(Item item) {
        orEither(item, failure -> LOG.warn("not valid", failure));
    }

    @Transactional
    public void handedOnHere(Item item, Consumer<RuntimeException> onFailure) {
        orEither(item, onFailure);
    }

    private void orEither(Item item, Consumer<RuntimeException> onFailure) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            onFailure.accept(e);
        }
    }

    @Transactional
    public void handedOnQuietly(Item item) {
        between(item, failure -> LOG.warn("not valid", failure));
    }

    private void between(Item item, Consumer<RuntimeException> onFailure) {
        orHandedOn(item, onFailure);
    }

    private void orHandedOn(Item item, Consumer<RuntimeException> onFailure) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            onFailure.accept(e);
        }
    }

    @Transactional
    public void functionOfAField(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            last.run();
        }
    }

    @Transactional
    public void functionOfAFieldInAHelper(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            finish(e);
        }
    }

    private void finish(RuntimeException failure) {
        first.accept(failure);
    }

    @Transactional
    public void joinedFunction(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            Function<String, String> twice = Function.<String>identity().andThen(Function.identity());
            LOG.warn("not valid", e, twice);
        }
    }
}
