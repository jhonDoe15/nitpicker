package shop;

import jakarta.persistence.EntityManager;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.context.annotation.Lazy;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;

/** Every method goes on after a failure that has already marked its transaction, so its commit fails. */
@Service
public class Reported {
    private static final Logger LOG = LoggerFactory.getLogger(Reported.class);

    private final Items items;
    private final Catalog catalog;
    private final Stockroom stockroom;
    private final Approvals approvals;
    private final Audits audits;
    private final Attempts attempts;
    private final EntityManager manager;
    private final TransactionTemplate template;
    private final Reported self;

    public Reported(
            Items items,
            Catalog catalog,
            Stockroom stockroom,
            Approvals approvals,
            Audits audits,
            Attempts attempts,
            EntityManager manager,
            TransactionTemplate template,
            @Lazy Reported self) {
        this.items = items;
        this.catalog = catalog;
        this.stockroom = stockroom;
        this.approvals = approvals;
        this.audits = audits;
        this.attempts = attempts;
        this.manager = manager;
        this.template = template;
        this.self = self;
    }

    @Transactional
    public int loopThatSkipsBadItems(List<Item> batch) {
        int added = 0;
        for (Item item : batch) {
            try {
                catalog.add(item); // reported
                added++;
            } catch (Exception e) {
                LOG.warn("skipped {}", item.getCode(), e);
            }
        }
        return added;
    }

    @Transactional
    public String answerInsteadOfFailure(Item item) {
        try {
            catalog.check(item); // reported
            return "ok";
        } catch (InvalidItem e) {
            return "invalid";
        }
    }

    @Transactional
    public Item fallbackForMissingRow(String code) {
        try {
            return catalog.require(code); // reported
        } catch (InvalidItem e) {
            return items.save(new Item(code, 1));
        }
    }

    @Transactional
    public Item duplicateReadAgain(Item item) {
        try {
            return items.saveAndFlush(item); // reported
        } catch (DataIntegrityViolationException e) {
            return null;
        }
    }

    @Transactional
    public void repositorySaveInLoop(List<Item> batch) {
        for (Item item : batch) {
            try {
                items.save(item); // reported
            } catch (Exception e) {
                LOG.warn("skipped {}", item.getCode(), e);
            }
        }
    }

    @Transactional
    public void updateQueryOfRepository(Item item) {
        try {
            items.recode("taken", 7); // reported
        } catch (DataIntegrityViolationException e) {
            LOG.warn("code is taken", e);
        }
    }

    @Transactional
    public void entityManagerFlush(Item item) {
        try {
            manager.persist(item); // reported
            manager.flush();
        } catch (RuntimeException e) {
            LOG.warn("code is taken", e);
        }
    }

    @Transactional
    public void retryInTheSameTransaction(Item item) {
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                catalog.add(item); // reported
                return;
            } catch (RuntimeException e) {
                LOG.warn("attempt {}", attempt, e);
            }
        }
    }

    @Transactional(readOnly = true)
    public String readOnlyTransaction(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
        return item.getCode();
    }

    @Transactional(noRollbackFor = Exception.class)
    public void noRollbackForOnTheOuterMethod(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void noRollbackForAroundRepository(Item item) {
        try {
            catalog.addSoftly(item); // reported
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void ownNewTransaction(Item item) {
        try {
            items.save(item); // reported
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void supportsJoins(Item item) {
        try {
            catalog.checkSupporting(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void mandatoryJoins(Item item) {
        try {
            catalog.addWithin(item); // reported
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void checkedExceptionWithRollbackFor(Path file) {
        try {
            catalog.readStrictly(file); // reported
        } catch (IOException e) {
            LOG.warn("not readable", e);
        }
    }

    @Transactional
    public void plainSqlInTheInnerMethod(Item item) {
        try {
            catalog.insertRow(item); // reported
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void remoteCallInTheInnerMethod(Item item) {
        try {
            catalog.announce(item); // reported
        } catch (Exception e) {
            LOG.warn("not announced", e);
        }
    }

    @Transactional
    public void annotationOnTheImplementation(Item item) {
        try {
            approvals.approve(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void annotationOnTheInterface(Item item) {
        try {
            audits.audit(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void annotationOnTheBaseClass(Item item) {
        try {
            stockroom.move(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void inheritedMethodOfTheBaseClass(Item item) {
        try {
            stockroom.store(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @UnitOfWork
    public void composedAnnotation(Item item) {
        try {
            stockroom.count(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @jakarta.transaction.Transactional
    public void jakartaAnnotation(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void throughPlainBean(Item item) {
        try {
            attempts.forward(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void ownMethodThatSaves(Item item) {
        try {
            saveOwn(item); // reported
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    private void saveOwn(Item item) {
        items.save(item);
    }

    @Transactional
    public void ownProxy(Item item) {
        try {
            self.checkOwn(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void checkOwn(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional
    public void catchInPrivateHelper(List<Item> batch) {
        for (Item item : batch) {
            checkQuietly(item);
        }
    }

    private void checkQuietly(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public boolean catchInAnotherBean(Item item) {
        return attempts.tryCheck(item);
    }

    @Transactional
    public Item catchInHelperThatRunsTheWork(String code) {
        return Attempts.orNull(() -> catalog.require(code)); // reported
    }

    @Transactional
    public void catchInForEach(List<Item> batch) {
        batch.forEach(
                item -> {
                    try {
                        catalog.check(item); // reported
                    } catch (InvalidItem e) {
                        LOG.warn("left out", e);
                    }
                });
    }

    public void transactionTemplate(Item item) {
        template.executeWithoutResult(
                status -> {
                    try {
                        catalog.check(item); // reported
                    } catch (InvalidItem e) {
                        LOG.warn("left out", e);
                    }
                });
    }

    @Transactional
    public void wrappedThenSwallowed(Item item) {
        try {
            try {
                catalog.check(item); // reported
            } catch (InvalidItem e) {
                throw new ImportFailed(e);
            }
        } catch (ImportFailed e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void swallowedOnOneBranch(Item item, boolean strict) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            if (strict) {
                throw e;
            }
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void laterFailureIsUnrelated(Item item, List<Item> batch) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
        if (batch.isEmpty()) {
            throw new IllegalArgumentException("nothing to import");
        }
    }

    @Transactional
    public void severalCallsOneCatch(Item item) {
        try {
            catalog.check(item); // reported
            catalog.add(item);
            items.save(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void twoCatches(Item first, Item second) {
        try {
            catalog.check(first); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
        try {
            catalog.check(second); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }
}
