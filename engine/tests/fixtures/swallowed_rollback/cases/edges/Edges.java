package edges;

import jakarta.persistence.EntityManager;
import jakarta.persistence.NoResultException;
import jakarta.persistence.PersistenceException;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;
import org.springframework.transaction.support.TransactionSynchronizationManager;
import shop.Catalog;
import shop.ImportFailed;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** Shapes beyond the ones that define the rule: lines that end in "reported" lose their transaction. */
@Service
public class Edges {
    private static final Logger LOG = LoggerFactory.getLogger(Edges.class);

    private final Catalog catalog;
    private final Items items;

    public Edges(Catalog catalog, Items items) {
        this.catalog = catalog;
        this.items = items;
    }

    @Transactional
    public void countedAndThrown(List<Item> batch) {
        int failures = 0;
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                failures++;
            }
        }
        if (failures > 0) {
            throw new ImportFailed(failures + " items are not valid");
        }
    }

    @Transactional
    public void errorsCollectedByAHelper(List<Item> batch) {
        List<String> errors = new ArrayList<>();
        for (Item item : batch) {
            collect(item, errors);
        }
        if (errors.size() > 0) {
            throw new ImportFailed(String.join(", ", errors));
        }
    }

    private void collect(Item item, List<String> errors) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            errors.add(item.getCode());
        }
    }

    @Transactional
    public void answerThrownTwoCallsUp(Item item) {
        if (!middle(item)) {
            throw new ImportFailed(item.getCode());
        }
    }

    private boolean middle(Item item) {
        return leaf(item);
    }

    private boolean leaf(Item item) {
        try {
            catalog.check(item);
            return true;
        } catch (InvalidItem e) {
            return false;
        }
    }

    @Transactional
    public void cleanedUpOnly(Item item) {
        try {
            catalog.check(item);
        } finally {
            LOG.info("checked {}", item.getCode());
        }
    }

    @Transactional
    public void rolledBackByAHelper(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            giveUp();
        }
    }

    private void giveUp() {
        TransactionAspectSupport.currentTransactionStatus().setRollbackOnly();
    }

    @Transactional
    public void ownMethodThatAsksForItsOwn(Item item) {
        try {
            checkApart(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void checkApart(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional
    public void referenceToAHelper(List<Item> batch) {
        batch.forEach(this::addOrLog);
    }

    private void addOrLog(Item item) {
        try {
            catalog.add(item); // reported
        } catch (RuntimeException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void referenceToAnotherBean(List<Item> batch) {
        try {
            batch.forEach(catalog::add); // reported
        } catch (RuntimeException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void writeInAnOptional(Optional<Item> wanted) {
        try {
            wanted.ifPresent(item -> items.saveAndFlush(item)); // reported
        } catch (RuntimeException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void rethrownByTheOuterHandler(Item item) {
        try {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                throw new ImportFailed(e);
            }
        } catch (ImportFailed e) {
            throw e;
        }
    }

    @Transactional
    public void nothingToRollBack(Item item) {
        try {
            item.getCode().length();
        } catch (RuntimeException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void recursive(Item item, int depth) {
        try {
            again(item, depth); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    private void again(Item item, int depth) {
        if (depth > 0) {
            again(item, depth - 1);
        }
        catalog.check(item);
    }

    @Transactional(readOnly = true)
    public void preview(List<Item> batch) {
        apply(batch, true);
    }

    private void apply(List<Item> batch, boolean dryRun) {
        for (Item item : batch) {
            try {
                applyOne(item, dryRun);
            } catch (RuntimeException e) {
                LOG.warn("left out", e);
            }
        }
    }

    private void applyOne(Item item, boolean dryRun) {
        if (!dryRun) {
            catalog.add(item);
        }
    }

    @Transactional
    public void rehearse(List<Item> batch) {
        for (Item item : batch) {
            try {
                addUnless(item, false); // reported
            } catch (RuntimeException e) {
                LOG.warn("left out", e);
            }
        }
    }

    private void addUnless(Item item, boolean dryRun) {
        if (!dryRun) {
            catalog.add(item);
        }
    }

    @Transactional
    public void laterOrNow(List<Item> batch) {
        if (!TransactionSynchronizationManager.isSynchronizationActive()) {
            for (Item item : batch) {
                try {
                    catalog.add(item);
                } catch (RuntimeException e) {
                    LOG.warn("left out", e);
                }
            }
        }
    }

    @Transactional
    public void seededByAFlush(Item item, EntityManager rows) {
        try {
            rows.createQuery("select i from Item i", Item.class).getSingleResult();
            rows.flush();
        } catch (NoResultException e) {
            LOG.debug("no row yet", e);
        }
    }

    @Transactional
    public void flushedAndLeftOut(EntityManager rows) {
        try {
            rows.flush(); // reported
        } catch (PersistenceException e) {
            LOG.warn("left out", e);
        }
    }
}
