package shop;

import jakarta.persistence.EntityManager;
import jakarta.persistence.NoResultException;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionDefinition;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;
import org.springframework.transaction.support.TransactionTemplate;
import org.springframework.web.client.RestTemplate;

/** Every method looks like one of {@link Reported}, and its commit does not fail behind its back. */
@Service
public class Silent {
    private static final Logger LOG = LoggerFactory.getLogger(Silent.class);

    private final Items items;
    private final IsolatedItems isolated;
    private final Catalog catalog;
    private final Stockroom stockroom;
    private final Labels labels;
    private final Attempts attempts;
    private final EntityManager manager;
    private final JdbcTemplate jdbc;
    private final TransactionTemplate template;
    private final TransactionTemplate apart;

    public Silent(
            Items items,
            IsolatedItems isolated,
            Catalog catalog,
            Stockroom stockroom,
            Labels labels,
            Attempts attempts,
            EntityManager manager,
            JdbcTemplate jdbc,
            TransactionTemplate template,
            PlatformTransactionManager transactions) {
        this.items = items;
        this.isolated = isolated;
        this.catalog = catalog;
        this.stockroom = stockroom;
        this.labels = labels;
        this.attempts = attempts;
        this.manager = manager;
        this.jdbc = jdbc;
        this.template = template;
        this.apart = new TransactionTemplate(transactions);
        this.apart.setPropagationBehavior(TransactionDefinition.PROPAGATION_REQUIRES_NEW);
    }

    public void noTransactionAround(List<Item> batch) {
        for (Item item : batch) {
            try {
                catalog.add(item);
            } catch (Exception e) {
                LOG.warn("skipped {}", item.getCode(), e);
            }
        }
    }

    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public void transactionSuspended(Item item) {
        try {
            catalog.add(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional(propagation = Propagation.SUPPORTS)
    public void transactionOnlyIfTheCallerHasOne(Item item) {
        try {
            catalog.add(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    public boolean catchInAnotherBeanWithoutTransaction(Item item) {
        return attempts.tryAlone(item);
    }

    @Transactional
    public void innerHasItsOwnTransaction(Item item) {
        try {
            catalog.addApart(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void innerHasASavepoint(Item item) {
        try {
            catalog.addNested(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void innerSuspendsTheTransaction(Item item) {
        try {
            catalog.addOutside(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void methodAnnotationWinsOverTheClass(Item item) {
        try {
            stockroom.moveApart(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void repositoryMethodHasItsOwnTransaction(Item item) {
        try {
            isolated.save(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void templateHasItsOwnTransaction(Item item) {
        try {
            apart.executeWithoutResult(status -> catalog.add(item));
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void exceptionExcludedFromRollback(Item item) {
        try {
            catalog.checkSoftly(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void checkedExceptionDoesNotRollBack(Path file) {
        try {
            catalog.read(file);
        } catch (IOException e) {
            LOG.warn("not readable", e);
        }
    }

    @Transactional
    public void catchOfAnotherException(Item item) {
        try {
            catalog.add(item);
        } catch (IllegalStateException e) {
            LOG.warn("closed", e);
        }
    }

    @Transactional
    public void innerOnlyReads(String code) {
        try {
            catalog.find(code);
            items.findByCode(code);
            items.findById(1L);
        } catch (Exception e) {
            LOG.warn("not read", e);
        }
    }

    @Transactional
    public void thrownAfterTheInnerCallReturned(String code) {
        try {
            catalog.find(code).orElseThrow(() -> new InvalidItem(code));
        } catch (InvalidItem e) {
            LOG.warn("unknown code", e);
        }
    }

    @Transactional
    public void plainMethodOfAnotherBean(Item item) {
        try {
            catalog.checkPlainly(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void ownMethodWithoutTheProxy(Item item) {
        try {
            checkOwn(item);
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
    public void objectMadeByHand(Item item) {
        Catalog plain = new Catalog(items, jdbc, new RestTemplate());
        try {
            plain.check(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void finalMethod(Item item) {
        try {
            catalog.checkFinally(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void oneImplementationWithoutTransaction(Item item) {
        try {
            labels.label(item);
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void plainSqlWithoutAProxy(Item item) {
        try {
            jdbc.update("insert into item (code, price) values (?, ?)", item.getCode(), item.getPrice());
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public Item noResultDoesNotMark(String code) {
        try {
            return manager.createQuery("select i from Item i where i.code = :code", Item.class)
                    .setParameter("code", code)
                    .getSingleResult();
        } catch (NoResultException e) {
            return null;
        }
    }

    @Transactional
    public void thrownAgain(Item item) {
        try {
            catalog.add(item);
        } catch (Exception e) {
            LOG.error("import failed", e);
            throw e;
        }
    }

    @Transactional
    public void thrownAsAnotherException(Item item) {
        try {
            catalog.add(item);
        } catch (Exception e) {
            throw new ImportFailed(e);
        }
    }

    @Transactional
    public void helperThatAlwaysThrows(Item item) {
        try {
            catalog.add(item);
        } catch (Exception e) {
            Attempts.fail(e);
        }
    }

    @Transactional
    public Item helperThatPassesTheFailureOn(String code) {
        return Attempts.orFail(() -> catalog.require(code));
    }

    @Transactional
    public void allFailuresThrownAtTheEnd(List<Item> batch) {
        List<String> errors = new ArrayList<>();
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                errors.add(item.getCode());
            }
        }
        if (!errors.isEmpty()) {
            throw new ImportFailed(String.join(", ", errors));
        }
    }

    @Transactional
    public void lastFailureThrownAtTheEnd(List<Item> batch) {
        RuntimeException last = null;
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                last = e;
            }
        }
        if (last != null) {
            throw last;
        }
    }

    @Transactional
    public String rolledBackOnPurpose(Item item) {
        try {
            catalog.add(item);
            return "ok";
        } catch (Exception e) {
            TransactionAspectSupport.currentTransactionStatus().setRollbackOnly();
            return "invalid";
        }
    }

    public String callbackRolledBackOnPurpose(Item item) {
        return template.execute(
                status -> {
                    try {
                        catalog.add(item);
                        return "ok";
                    } catch (Exception e) {
                        status.setRollbackOnly();
                        return "invalid";
                    }
                });
    }

    @Transactional
    public void asynchronousMethod(Item item) {
        try {
            catalog.addLater(item);
        } catch (Exception e) {
            LOG.warn("not started", e);
        }
    }

    @Transactional
    public void onAnotherThread(Item item) {
        CompletableFuture.runAsync(
                        () -> {
                            try {
                                catalog.add(item);
                            } catch (Exception e) {
                                LOG.warn("left out", e);
                            }
                        })
                .join();
    }
}
