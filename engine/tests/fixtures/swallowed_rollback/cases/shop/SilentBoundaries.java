package shop;

import notes.Note;
import notes.Notes;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionSynchronization;
import org.springframework.transaction.support.TransactionSynchronizationManager;
import org.springframework.transaction.support.TransactionTemplate;

/** What fails is outside of the transaction that is open around the catch, or none is open. */
@Service
public class SilentBoundaries {
    private static final Logger LOG = LoggerFactory.getLogger(SilentBoundaries.class);

    private final Catalog catalog;
    private final Boundaries boundaries;
    private final Cellar cellar;
    private final Notes notes;
    private final TransactionTemplate newTransaction;

    public SilentBoundaries(
            Catalog catalog,
            Boundaries boundaries,
            Cellar cellar,
            Notes notes,
            @Qualifier("newTransaction") TransactionTemplate newTransaction) {
        this.catalog = catalog;
        this.boundaries = boundaries;
        this.cellar = cellar;
        this.notes = notes;
        this.newTransaction = newTransaction;
    }

    @Transactional
    public void anotherStore(Item item) {
        try {
            notes.save(new Note(item.getCode()));
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void beanThatRunsWorkApart(Item item) {
        try {
            boundaries.apart(() -> catalog.add(item));
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void injectedTemplateForNewTransactions(Item item) {
        try {
            newTransaction.executeWithoutResult(status -> catalog.add(item));
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void jakartaMethodWithItsOwnTransaction(Item item) {
        try {
            boundaries.checkApart(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void anotherTransactionManager(Item item) {
        try {
            boundaries.checkInAnotherDatabase(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void inheritedFromAClassWithoutTheAnnotation(Item item) {
        try {
            cellar.store(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    public void annotationOnAPrivateMethod(Item item) {
        hidden(item);
    }

    @Transactional
    private void hidden(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void afterTheCommit(Item item) {
        TransactionSynchronizationManager.registerSynchronization(
                new TransactionSynchronization() {
                    @Override
                    public void afterCommit() {
                        try {
                            catalog.check(item);
                        } catch (InvalidItem e) {
                            LOG.warn("left out", e);
                        }
                    }
                });
    }
}
