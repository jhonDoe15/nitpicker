package kept;

import java.util.function.Consumer;
import java.util.function.Function;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;
import org.springframework.util.ReflectionUtils;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;

/** What the `catch` calls is an interface, a method a subclass replaces, or a function. */
@Service
public class Behind {
    private static final Logger LOG = LoggerFactory.getLogger(Behind.class);

    private final Catalog catalog;
    private final Only only;
    private final Either either;
    private final Quiet quiet;

    public Behind(Catalog catalog, Only only, Either either, Quiet quiet) {
        this.catalog = catalog;
        this.only = only;
        this.either = either;
        this.quiet = quiet;
    }

    enum Level {
        LOW,
        HIGH
    }

    interface Only {
        void always(RuntimeException failure);

        void known(RuntimeException failure);

        void undo();

        void verify(boolean good);

        void level(Level level);

        void name(String name);
    }

    @Service
    static class OnlyOne implements Only {
        @Override
        public void always(RuntimeException failure) {
            throw failure;
        }

        @Override
        public void known(RuntimeException failure) {
            if (failure instanceof InvalidItem) {
                throw failure;
            }
            LOG.warn("not known", failure);
        }

        @Override
        public void undo() {
            TransactionAspectSupport.currentTransactionStatus().setRollbackOnly();
        }

        @Override
        public void verify(boolean good) {
            if (!good) {
                throw new ImportFailed("not valid");
            }
        }

        @Override
        public void level(Level level) {
            switch (level) {
                case HIGH:
                    throw new ImportFailed("high");
                default:
                    LOG.warn("low", level);
            }
        }

        @Override
        public void name(String name) {
            if ("stop".equals(name)) {
                throw new ImportFailed(name);
            }
        }
    }

    interface Either {
        void failed(RuntimeException failure);
    }

    @Service
    static class First implements Either {
        @Override
        public void failed(RuntimeException failure) {
            throw failure;
        }
    }

    @Service
    static class Second implements Either {
        @Override
        public void failed(RuntimeException failure) {
            LOG.warn("not valid", failure);
        }
    }

    interface Quiet {
        void failed(RuntimeException failure);
    }

    @Service
    static class QuietOne implements Quiet {
        @Override
        public void failed(RuntimeException failure) {
            LOG.warn("not valid", failure);
        }
    }

    abstract static class Steps {
        private final Catalog catalog;

        Steps(Catalog catalog) {
            this.catalog = catalog;
        }

        @Transactional
        public void step(Item item) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                failed(e);
            }
        }

        protected void failed(RuntimeException failure) {
            LOG.warn("not valid", failure);
        }
    }

    @Service
    static class StrictSteps extends Steps {
        StrictSteps(Catalog catalog) {
            super(catalog);
        }

        @Override
        protected void failed(RuntimeException failure) {
            throw failure;
        }
    }

    @Transactional
    public void onlyOneThrows(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            only.always(e);
        }
    }

    @Transactional
    public void onlyOneThrowsTheKnown(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            only.known(e);
        }
    }

    @Transactional
    public void onlyOneRollsBack(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            only.undo();
        }
    }

    @Transactional
    public void verifiedAfterwards(Item item) {
        boolean good = true;
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            good = false;
        }
        only.verify(good);
    }

    @Transactional
    public void levelGiven(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            only.level(Level.HIGH);
        }
    }

    @Transactional
    public void nameGiven(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            only.name("stop");
        }
    }

    @Transactional
    public void oneOfTwoThrows(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            either.failed(e);
        }
    }

    @Transactional
    public void onlyOneIsQuiet(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            quiet.failed(e);
        }
    }

    @Transactional
    public void functionThatThrows(Item item) {
        orElse(item, failure -> {
            throw failure;
        });
    }

    private void orElse(Item item, Consumer<RuntimeException> onFailure) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            onFailure.accept(e);
        }
    }

    @Transactional
    public String functionThatAnswers(Item item) {
        return orAnswer(item, failure -> "none");
    }

    private String orAnswer(Item item, Function<RuntimeException, String> answer) {
        try {
            catalog.check(item); // reported
            return item.getCode();
        } catch (InvalidItem e) {
            return answer.apply(e);
        }
    }

    @Transactional
    public void reflectionHandled(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            ReflectionUtils.handleReflectionException(e);
        }
    }
}
