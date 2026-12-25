package kept;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import kept.catalog.ImportResult;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.util.Assert;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** The failure is kept in an object, and thrown from there or not. */
@Service
public class Kept {
    private static final Logger LOG = LoggerFactory.getLogger(Kept.class);

    private final Catalog catalog;
    private final Items items;

    public Kept(Catalog catalog, Items items) {
        this.catalog = catalog;
        this.items = items;
    }

    static class Notes {
        private final List<String> all = new ArrayList<>();

        void issue(String text) {
            all.add(text);
        }

        String issued() {
            return String.join(", ", all);
        }

        boolean any() {
            return !all.isEmpty();
        }
    }

    @Transactional
    public void resultOfACatalogPackage(Item item) {
        ImportResult result = new ImportResult();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            result.fail(e.getMessage());
        }
        if (result.failed()) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void issueNoted(Item item) {
        Notes notes = new Notes();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            notes.issue(item.getCode());
        }
        if (notes.any()) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void notesOnlyRead(Item item) {
        Notes notes = new Notes();
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("not valid", notes);
        }
        if (notes.any()) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void batchThatFinishes(List<Item> all) {
        new Batch(catalog).run(all);
    }

    @Transactional
    public void batchClosedByTheCaller(List<Item> all) {
        Batch batch = new Batch(catalog);
        for (Item item : all) {
            batch.note(item);
        }
        batch.close();
    }

    @Transactional
    public void batchClosedForAnotherReason(List<Item> all) {
        Batch batch = new Batch(catalog);
        for (Item item : all) {
            batch.skip(item);
        }
        batch.close(10);
    }

    private List<RuntimeException> failures(List<Item> all) {
        List<RuntimeException> failures = new ArrayList<>();
        for (Item item : all) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                failures.add(e);
            }
        }
        return failures;
    }

    @Transactional
    public void eachThrown(List<Item> all) {
        failures(all).forEach(failure -> {
            throw failure;
        });
    }

    @Transactional
    public void firstThrown(List<Item> all) {
        failures(all).stream().findFirst().ifPresent(failure -> {
            throw failure;
        });
    }

    @Transactional
    public void eachLogged(List<Item> all) {
        List<RuntimeException> failures = new ArrayList<>();
        for (Item item : all) {
            try {
                catalog.check(item); // reported
            } catch (InvalidItem e) {
                failures.add(e);
            }
        }
        failures.forEach(failure -> LOG.warn("not valid", failure));
    }

    private Optional<RuntimeException> failure(Item item) {
        try {
            catalog.check(item);
            return Optional.empty();
        } catch (InvalidItem e) {
            return Optional.of(e);
        }
    }

    @Transactional
    public void optionalThrown(Item item) {
        failure(item).ifPresent(failure -> {
            throw failure;
        });
    }

    @Transactional
    public String futureJoined(Item item) {
        CompletableFuture<String> code = new CompletableFuture<>();
        try {
            catalog.check(item);
            code.complete(item.getCode());
        } catch (InvalidItem e) {
            code.completeExceptionally(e);
        }
        return code.join();
    }

    @Transactional
    public CompletableFuture<String> failedFuture(Item item) {
        try {
            catalog.check(item);
            return CompletableFuture.completedFuture(item.getCode());
        } catch (InvalidItem e) {
            return CompletableFuture.failedFuture(e);
        }
    }

    @Transactional
    public CompletableFuture<String> futureWithAnotherAnswer(Item item) {
        try {
            catalog.check(item); // reported
            return CompletableFuture.completedFuture(item.getCode());
        } catch (InvalidItem e) {
            return CompletableFuture.completedFuture("none");
        }
    }

    /** The usual get-or-create: the read cannot save a transaction that the failed insert has marked. */
    @Transactional
    public Item createdOrRead(String code) {
        try {
            return items.saveAndFlush(new Item(code, 1)); // reported
        } catch (DataIntegrityViolationException e) {
            return items.findByCode(code).orElseThrow();
        }
    }

    @Transactional
    public void helperThatChecksItsText(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            record(item.getCode(), e.getMessage());
        }
    }

    private void record(String code, String text) {
        if (code == null) {
            throw new IllegalArgumentException("code");
        }
        LOG.warn(code, text);
    }

    @Transactional
    public void helperThatWritesAReport(Item item) {
        StringBuilder report = new StringBuilder();
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            append(report, e);
            record(report.toString(), "not valid");
        }
    }

    private void append(StringBuilder report, RuntimeException failure) {
        report.append(failure);
    }

    @Transactional
    public void helperThatMayThrowTheFailure(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            passOn(item.getCode(), e);
        }
    }

    private void passOn(String code, RuntimeException failure) {
        if (!code.isEmpty()) {
            throw failure;
        }
    }

    @Transactional
    public void listThrownInTheHandler(Item item) {
        List<RuntimeException> failures = new ArrayList<>();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            failures.add(e);
            throwAny(failures);
        }
    }

    private void throwAny(List<RuntimeException> failures) {
        if (!failures.isEmpty()) {
            throw failures.get(0);
        }
    }

    @Transactional
    public void assertedInTheHandler(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            Assert.isTrue(false, "not valid");
        }
    }
}
