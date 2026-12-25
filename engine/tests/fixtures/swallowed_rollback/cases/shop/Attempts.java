package shop;

import java.util.function.Supplier;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Component;

/** Helpers without a transaction of their own that swallow or pass on what fails. */
@Component
public class Attempts {
    private static final Logger LOG = LoggerFactory.getLogger(Attempts.class);

    private final Catalog catalog;

    public Attempts(Catalog catalog) {
        this.catalog = catalog;
    }

    /** Only {@link Reported#catchInAnotherBean} calls it, inside its transaction. */
    public boolean tryCheck(Item item) {
        try {
            catalog.check(item); // reported
            return true;
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
            return false;
        }
    }

    /** Its caller throws when it returns {@code false}, so the failure still ends the transaction. */
    public boolean tryOrTell(Item item) {
        try {
            catalog.check(item);
            return true;
        } catch (InvalidItem e) {
            return false;
        }
    }

    /** Only {@link Silent#catchInAnotherBeanWithoutTransaction} calls it, which has no transaction. */
    public boolean tryAlone(Item item) {
        try {
            catalog.check(item);
            return true;
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
            return false;
        }
    }

    public void forward(Item item) {
        catalog.check(item);
    }

    static <T> T orNull(Supplier<T> work) {
        try {
            return work.get();
        } catch (RuntimeException e) {
            LOG.warn("left out", e);
            return null;
        }
    }

    static <T> T orFail(Supplier<T> work) {
        try {
            return work.get();
        } catch (RuntimeException e) {
            throw new ImportFailed(e);
        }
    }

    static void fail(Exception cause) {
        LOG.error("import failed", cause);
        throw new ImportFailed(cause);
    }
}
