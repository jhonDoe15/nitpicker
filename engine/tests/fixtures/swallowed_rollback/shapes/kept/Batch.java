package kept;

import java.util.ArrayList;
import java.util.List;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;

/** An object that does the work and keeps its failures. */
class Batch {
    private final Catalog catalog;
    private final List<String> errors = new ArrayList<>();
    private boolean failed;
    private int done;

    Batch(Catalog catalog) {
        this.catalog = catalog;
    }

    void run(List<Item> items) {
        for (Item item : items) {
            flag(item);
        }
        finish();
    }

    private void flag(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            failed = true;
        }
    }

    void note(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            errors.add(item.getCode());
        }
    }

    void skip(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            errors.add(item.getCode());
        }
    }

    private void finish() {
        if (failed) {
            throw new ImportFailed("some items are not valid");
        }
    }

    void close() {
        throwIfAny();
    }

    private void throwIfAny() {
        if (!errors.isEmpty()) {
            throw new ImportFailed(errors.toString());
        }
    }

    void close(int expected) {
        if (done > expected) {
            throw new ImportFailed("more than expected");
        }
    }
}
