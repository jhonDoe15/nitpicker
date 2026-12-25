package office;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** A bulk import and its neighbours: some promise to skip a bad item and cannot, some keep the promise. */
@Service
public class CatalogImport {
    private static final Logger LOG = LoggerFactory.getLogger(CatalogImport.class);

    public record Outcome(int imported, List<String> skipped) {}

    private final Items items;
    private final Catalog catalog;
    private final Progress progress;
    private final TransactionTemplate template;

    public CatalogImport(Items items, Catalog catalog, Progress progress, TransactionTemplate template) {
        this.items = items;
        this.catalog = catalog;
        this.progress = progress;
        this.template = template;
    }

    @Transactional
    public Outcome importAll(List<Item> batch) {
        List<String> skipped = new ArrayList<>();
        int done = 0;
        for (Item item : batch) {
            if (item.getCode() == null || item.getCode().isBlank()) {
                continue;
            }
            tell(done, batch.size());
            try {
                Optional<Item> known = catalog.find(item.getCode());
                if (known.isPresent() && known.get().getPrice() == item.getPrice()) {
                    continue;
                }
                catalog.add(item); // reported
            } catch (Exception e) {
                LOG.warn("Failed to import {}: {}", item.getCode(), e.getMessage());
                skipped.add(item.getCode());
            } finally {
                done++;
            }
        }
        tell(done, batch.size());
        return new Outcome(done - skipped.size(), skipped);
    }

    /** The same promise, kept: each item has a transaction of its own. */
    public Outcome importEach(List<Item> batch) {
        List<String> skipped = new ArrayList<>();
        int done = 0;
        for (Item item : batch) {
            tell(done, batch.size());
            try {
                template.executeWithoutResult(status -> catalog.add(item));
            } catch (Exception e) {
                LOG.warn("Failed to import {}: {}", item.getCode(), e.getMessage());
                skipped.add(item.getCode());
            } finally {
                done++;
            }
        }
        return new Outcome(done - skipped.size(), skipped);
    }

    /** All or nothing: the caller hears of every bad item, and nothing is kept. */
    @Transactional
    public Outcome importStrictly(List<Item> batch) {
        List<String> refused = new ArrayList<>();
        for (Item item : batch) {
            try {
                catalog.add(item);
            } catch (InvalidItem e) {
                refused.add(item.getCode());
            }
        }
        if (!refused.isEmpty()) {
            throw new ImportFailed("refused: " + refused);
        }
        return new Outcome(batch.size(), refused);
    }

    /** The lookup itself fails for nobody, only the code after it throws. */
    @Transactional
    public int reprice(List<Item> batch) {
        int changed = 0;
        for (Item item : batch) {
            try {
                Item known = items.findByCode(item.getCode()).orElseThrow(() -> new InvalidItem(item.getCode()));
                changed += known.getPrice() == item.getPrice() ? 0 : 1;
            } catch (InvalidItem e) {
                LOG.info("{} is not in the catalog", item.getCode());
            }
        }
        return changed;
    }

    @Transactional
    public void importFirst(List<Item> batch) {
        addOrLog(batch.get(0));
    }

    @Transactional
    public void importLast(List<Item> batch) {
        addOrLog(batch.get(batch.size() - 1));
    }

    /** Two transactions reach it, and it is one mistake. */
    private void addOrLog(Item item) {
        try {
            catalog.add(item); // reported
        } catch (RuntimeException e) {
            LOG.warn("Failed to import {}", item.getCode(), e);
        }
    }

    private void tell(int done, int total) {
        try {
            progress.send(total == 0 ? 100 : done * 100 / total);
        } catch (Exception e) {
            LOG.warn("Failed to send the progress", e);
        }
    }
}
