package answers;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;
import org.springframework.util.Assert;
import org.springframework.util.ReflectionUtils;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;

/** The failure is caught, but the method still ends in an exception because of it. */
@Service
public class Answers {
    private static final Logger LOG = LoggerFactory.getLogger(Answers.class);

    private final Catalog catalog;

    public Answers(Catalog catalog) {
        this.catalog = catalog;
    }

    /** What a method hands back about its work. */
    static class Outcome {
        private final List<String> errors = new ArrayList<>();
        private boolean good = true;

        void setGood(boolean good) {
            this.good = good;
        }

        boolean isGood() {
            return good;
        }

        void fail(String message) {
            errors.add(message);
        }

        boolean failed() {
            return !errors.isEmpty();
        }
    }

    @Transactional
    public void outcomeSet(Item item) {
        Outcome outcome = new Outcome();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            outcome.setGood(false);
        }
        if (!outcome.isGood()) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void outcomeOfAHelper(Item item) {
        if (judged(item).failed()) {
            throw new ImportFailed(item.getCode());
        }
    }

    private Outcome judged(Item item) {
        Outcome outcome = new Outcome();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            outcome.fail(e.getMessage());
        }
        return outcome;
    }

    @Transactional
    public void nothingFound(Item item) {
        String found = null;
        try {
            catalog.check(item);
            found = item.getCode();
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
        if (found == null) {
            throw new ImportFailed("nothing found");
        }
    }

    @Transactional
    public void nothingToRequire(Item item) {
        String found = null;
        try {
            catalog.check(item);
            found = item.getCode();
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
        Objects.requireNonNull(found);
    }

    @Transactional
    public void notDoneInFinally(Item item) {
        boolean done = false;
        try {
            catalog.check(item);
            done = true;
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        } finally {
            if (!done) {
                throw new ImportFailed(item.getCode());
            }
        }
    }

    @Transactional
    public void fewerThanAll(List<Item> batch) {
        int good = 0;
        for (Item item : batch) {
            try {
                catalog.check(item);
                good++;
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }
        if (good != batch.size()) {
            throw new ImportFailed("some items are not valid");
        }
    }

    @Transactional
    public void keptInAnArray(Item item) {
        Exception[] last = new Exception[1];
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            last[0] = e;
        }
        if (last[0] != null) {
            throw new ImportFailed(last[0]);
        }
    }

    @Transactional
    public void suppressedInOne(List<Item> batch) {
        ImportFailed all = new ImportFailed("items");
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                all.addSuppressed(e);
            }
        }
        if (all.getSuppressed().length > 0) {
            throw all;
        }
    }

    @Transactional
    public void joinedMessages(List<Item> batch) {
        StringBuilder errors = new StringBuilder();
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                errors.append(e.getMessage());
            }
        }
        if (errors.length() > 0) {
            throw new ImportFailed(errors.toString());
        }
    }

    @Transactional
    public String codeInASwitch(Item item) {
        int code = 0;
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            code = 1;
        }
        switch (code) {
            case 0:
                return "good";
            case 1:
                throw new ImportFailed("not valid");
            default:
                throw new ImportFailed("not known");
        }
    }

    @Transactional
    public void asserted(List<Item> batch) {
        List<String> errors = new ArrayList<>();
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                errors.add(e.getMessage());
            }
        }
        Assert.isTrue(errors.isEmpty(), "some items are not valid");
    }

    @Transactional
    public String emptyThenThrown(Item item) {
        return checked(item).orElseThrow(() -> new ImportFailed(item.getCode()));
    }

    private Optional<String> checked(Item item) {
        try {
            catalog.check(item);
            return Optional.of(item.getCode());
        } catch (InvalidItem e) {
            return Optional.empty();
        }
    }

    @Transactional
    public String emptyWithAnotherAnswer(Item item) {
        return tolerated(item).orElse("none");
    }

    private Optional<String> tolerated(Item item) {
        try {
            catalog.check(item); // reported
            return Optional.of(item.getCode());
        } catch (InvalidItem e) {
            return Optional.empty();
        }
    }

    @Transactional
    public void askedForTheMark(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
        if (TransactionAspectSupport.currentTransactionStatus().isRollbackOnly()) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void helperOfAHelperThrows(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            onFailure(e);
        }
    }

    private void onFailure(RuntimeException failure) {
        LOG.warn("not valid", failure);
        passOn(failure);
    }

    private void passOn(RuntimeException failure) {
        throw new ImportFailed(failure);
    }

    @Transactional
    public void libraryThrows(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            ReflectionUtils.rethrowRuntimeException(e);
        }
    }

    @Transactional
    public void thrownWhenItIsThatOne(Item item) {
        try {
            catalog.check(item);
        } catch (RuntimeException e) {
            if (e instanceof InvalidItem) {
                throw e;
            }
        }
    }

    @Transactional
    public void ignoredWhenOfAnotherClass(Item item, Class<?> ignored) {
        try {
            catalog.check(item);
        } catch (RuntimeException e) {
            if (!e.getClass().equals(ignored)) {
                throw e;
            }
        }
    }

    @Transactional
    public void ignoredWhenItIsThatOne(Item item) {
        try {
            catalog.check(item); // reported
        } catch (RuntimeException e) {
            if (!(e instanceof InvalidItem)) {
                throw e;
            }
        }
    }
}
