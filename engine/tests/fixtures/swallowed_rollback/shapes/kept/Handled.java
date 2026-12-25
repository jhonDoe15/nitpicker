package kept;

import java.util.ArrayList;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.util.Assert;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** A helper that is called in the `catch`, and throws because of the failure or only checks what it is given. */
@Service
public class Handled {
    private static final Logger LOG = LoggerFactory.getLogger(Handled.class);

    private final Catalog catalog;
    private final Items items;
    private final Checks checks;

    public Handled(Catalog catalog, Items items, Checks checks) {
        this.catalog = catalog;
        this.items = items;
        this.checks = checks;
    }

    static class Result {
        private boolean good = true;
        private String text;

        static Result failed(String text) {
            Result result = new Result();
            result.fail(text);
            return result;
        }

        void fail(String text) {
            this.good = false;
            this.text = text;
        }

        void orThrow() {
            if (!good) {
                throw new ImportFailed(text);
            }
        }
    }

    @Service
    static class Checks {
        private final Items items;

        Checks(Items items) {
            this.items = items;
        }

        void verify(Result result) {
            if (!result.good) {
                throw new ImportFailed(result.text);
            }
        }

        void one(String code, boolean strict) {
            if (strict) {
                throw new ImportFailed(code);
            }
        }

        void exists(Object given) {
            if (given == null) {
                throw new ImportFailed("missing");
            }
        }

        void free(String code) {
            if (items.findByCode(code).isPresent()) {
                throw new ImportFailed(code);
            }
        }
    }

    /** It keeps the failure in a field of its own and checks that field at once. */
    static class Worker {
        private final Catalog catalog;
        private boolean failed;

        Worker(Catalog catalog) {
            this.catalog = catalog;
        }

        void work(Item item) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                failed = true;
                verify();
            }
        }

        private void verify() {
            if (failed) {
                throw new ImportFailed("not valid");
            }
        }
    }

    @Transactional
    public void messagesChecked(Item item) {
        List<String> errors = new ArrayList<>();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            errors.add(e.getMessage());
            failIfAny(errors);
        }
    }

    private void failIfAny(List<String> errors) {
        if (!errors.isEmpty()) {
            throw new ImportFailed(errors.toString());
        }
    }

    @Transactional
    public void messagesAsserted(Item item) {
        List<String> errors = new ArrayList<>();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            errors.add(e.getMessage());
            Assert.isTrue(errors.isEmpty(), "not valid");
        }
    }

    @Transactional
    public void flagChecked(Item item) {
        boolean good = true;
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            good = false;
            failUnless(good);
        }
    }

    private void failUnless(boolean good) {
        if (!good) {
            throw new ImportFailed("not valid");
        }
    }

    @Transactional
    public void resultVerified(Item item) {
        Result result = new Result();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            result.fail(e.getMessage());
            checks.verify(result);
        }
    }

    @Transactional
    public void resultThatThrows(Item item) {
        Result result = new Result();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            result.fail(e.getMessage());
            result.orThrow();
        }
    }

    @Transactional
    public void madeResultVerified(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            checks.verify(Result.failed(e.getMessage()));
        }
    }

    @Transactional
    public void ownStateVerified(Item item) {
        new Worker(catalog).work(item);
    }

    @Transactional
    public void strictHelper(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            checks.one(item.getCode(), true);
        }
    }

    @Transactional
    public void lenientHelper(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            checks.one(item.getCode(), false);
        }
    }

    @Transactional
    public void madeResultOnlyExists(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            checks.exists(Result.failed(e.getMessage()));
        }
    }

    @Transactional
    public void eachResultThrows(List<Item> batch) {
        batch.stream().map(this::judged).toList().forEach(Result::orThrow);
    }

    private Result judged(Item item) {
        try {
            catalog.check(item);
            return new Result();
        } catch (InvalidItem e) {
            return Result.failed(e.getMessage());
        }
    }

    /** Both classes have a field with this name, and they are not the same one. */
    @Transactional
    public void fieldOfTheSameName(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
            items.save(new Item("audit", 1));
        }
        checks.free("nothing");
    }
}
