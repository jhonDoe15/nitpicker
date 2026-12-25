package works;

import java.util.concurrent.Callable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.scheduling.annotation.Async;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import shop.Catalog;
import shop.InvalidItem;
import shop.Item;

/** Which code a call runs, and whose exception arrives at the `catch`. */
@Service
public class Works {
    private static final Logger LOG = LoggerFactory.getLogger(Works.class);

    private final Step step;
    private final Only only;
    private final Lookups lookups;
    private final Catalog catalog;

    public Works(Step step, Only only, Lookups lookups, Catalog catalog) {
        this.step = step;
        this.only = only;
        this.lookups = lookups;
        this.catalog = catalog;
    }

    interface Step {
        void run(Item item);
    }

    @Service
    static class CheckStep implements Step {
        private final Catalog catalog;

        CheckStep(Catalog catalog) {
            this.catalog = catalog;
        }

        @Override
        @Transactional
        public void run(Item item) {
            catalog.check(item);
        }
    }

    @Service
    static class QuietStep implements Step {
        private final Catalog catalog;

        QuietStep(Catalog catalog) {
            this.catalog = catalog;
        }

        @Override
        public void run(Item item) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }
    }

    interface Only {
        void run(Item item);
    }

    @Service
    static class OnlyOne implements Only {
        @Override
        @Transactional
        public void run(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }

    static class Stop extends RuntimeException {}

    /** A lookup in a callback, as a library class around a session or a user runs it. */
    @Service
    @Transactional(rollbackFor = Throwable.class)
    static class Lookups {
        private final Catalog catalog;

        Lookups(Catalog catalog) {
            this.catalog = catalog;
        }

        public boolean known(String code) {
            return as(() -> catalog.find(code).isPresent());
        }

        private static <T> T as(Callable<T> work) {
            try {
                return work.call();
            } catch (RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        }

        @Async
        public void later(Item item) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional
    public void oneOfSeveralSteps(Item item) {
        step.run(item);
    }

    @Transactional
    public void catchAroundOneOfSeveralSteps(Item item) {
        try {
            step.run(item);
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }

    @Transactional
    public void theOnlyImplementation(Item item) {
        try {
            only.run(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }

    @Transactional
    public void ownExceptionAroundALookup(Item item) {
        try {
            if (!lookups.known(item.getCode())) {
                throw new Stop();
            }
        } catch (Stop e) {
            LOG.warn("not known", e);
        }
    }

    @Transactional
    public void anyExceptionAroundALookup(Item item) {
        try {
            lookups.known(item.getCode());
        } catch (Exception e) {
            LOG.warn("not known", e);
        }
    }

    @Transactional
    public void workOnAnotherThread(Item item) {
        try {
            lookups.later(item);
        } catch (RuntimeException e) {
            LOG.warn("not valid", e);
        }
    }

    public void importOne(Item item) {
        importRow(item);
    }

    /** Only the object itself calls it, so no proxy opens a transaction. */
    @Transactional
    public void importRow(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }
}
