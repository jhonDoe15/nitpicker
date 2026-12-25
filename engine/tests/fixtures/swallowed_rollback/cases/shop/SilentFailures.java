package shop;

import jakarta.persistence.EntityManager;
import jakarta.persistence.PersistenceException;
import java.nio.file.Path;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** The failure that can arrive has not marked the transaction, cannot arrive, or still ends the transaction. */
@Service
public class SilentFailures {
    private static final Logger LOG = LoggerFactory.getLogger(SilentFailures.class);

    private final Items items;
    private final Tickets tickets;
    private final Catalog catalog;
    private final Boundaries boundaries;
    private final Attempts attempts;
    private final EntityManager manager;
    private final JdbcTemplate jdbc;

    public SilentFailures(
            Items items,
            Tickets tickets,
            Catalog catalog,
            Boundaries boundaries,
            Attempts attempts,
            EntityManager manager,
            JdbcTemplate jdbc) {
        this.items = items;
        this.tickets = tickets;
        this.catalog = catalog;
        this.boundaries = boundaries;
        this.attempts = attempts;
        this.manager = manager;
        this.jdbc = jdbc;
    }

    @Transactional
    public void broadCatchOfAnExcludedException(Item item) {
        try {
            catalog.checkSoftly(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void broadCatchOfACheckedException(Path file) {
        try {
            catalog.read(file);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void broadCatchAroundAMethodThatHandlesItsFailure(Item item) {
        try {
            boundaries.checkInside(item);
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public Item broadCatchOfNoResult(String code) {
        try {
            return manager.createQuery("select i from Item i where i.code = :code", Item.class)
                    .setParameter("code", code)
                    .getSingleResult();
        } catch (Exception e) {
            return null;
        }
    }

    @Transactional
    public Integer emptyResultWithoutAProxy(String code) {
        try {
            return jdbc.queryForObject("select price from item where code = ?", Integer.class, code);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    /** A repository throws Spring's exceptions, so this one never arrives and the failure goes on. */
    @Transactional
    public void persistenceExceptionOfARepository(Item item) {
        try {
            items.saveAndFlush(item);
        } catch (PersistenceException e) {
            LOG.warn("left out", e);
        }
    }

    /** An entity manager throws the exceptions of JPA, so this one never arrives. */
    @Transactional
    public void springExceptionOfAnEntityManager(Item item) {
        try {
            manager.persist(item);
        } catch (DataIntegrityViolationException e) {
            LOG.warn("left out", e);
        }
    }

    /** The insert runs at the commit, after the catch. */
    @Transactional
    public void saveThatInsertsAtTheCommit(String code) {
        try {
            tickets.save(new Ticket(code));
        } catch (DataIntegrityViolationException e) {
            LOG.warn("left out", e);
        }
    }

    /** The row exists, so {@code save} writes nothing before the commit. */
    @Transactional
    public void saveOfALoadedRow(Item item) {
        Item known = items.findByCode(item.getCode()).orElse(null);
        if (known == null) {
            return;
        }
        try {
            items.save(known);
        } catch (DataIntegrityViolationException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void firstHandlerThrowsOn(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            throw e;
        } catch (Exception e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void callerOfAHelperBeanThrows(Item item) {
        if (!attempts.tryOrTell(item)) {
            throw new ImportFailed(item.getCode());
        }
    }

    @Transactional
    public void callerOfAPrivateHelperThrows(Item item) {
        if (!valid(item)) {
            throw new ImportFailed(item.getCode());
        }
    }

    private boolean valid(Item item) {
        try {
            catalog.check(item);
            return true;
        } catch (InvalidItem e) {
            return false;
        }
    }

    @Transactional
    public void flagThrownAtTheEnd(List<Item> batch) {
        boolean failed = false;
        for (Item item : batch) {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                failed = true;
            }
        }
        if (failed) {
            throw new ImportFailed("some items are not valid");
        }
    }
}
