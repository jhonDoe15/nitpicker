package shop;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataAccessException;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;

/** More failures that have marked the transaction: several handlers, reads that throw, and callers that open it. */
@Service
public class ReportedMore {
    private static final Logger LOG = LoggerFactory.getLogger(ReportedMore.class);

    private final Catalog catalog;
    private final Tickets tickets;
    private final Supporting supporting;
    private final TransactionTemplate template;

    public ReportedMore(Catalog catalog, Tickets tickets, Supporting supporting, TransactionTemplate template) {
        this.catalog = catalog;
        this.tickets = tickets;
        this.supporting = supporting;
        this.template = template;
    }

    @Transactional
    public void oneHandlerForTwoExceptions(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem | IllegalStateException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void twoHandlersThatGoOn(Item item) {
        try {
            catalog.add(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        } catch (DataAccessException e) {
            LOG.warn("not stored", e);
        }
    }

    @Transactional
    public void secondHandlerGoesOn(Item item) {
        try {
            catalog.add(item); // reported
        } catch (InvalidItem e) {
            throw e;
        } catch (DataAccessException e) {
            LOG.warn("not stored", e);
        }
    }

    @Transactional
    public Integer emptyResultThroughAProxy(String code) {
        try {
            return catalog.price(code); // reported
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    @Transactional
    public void flushOfASequenceId(String code) {
        try {
            tickets.saveAndFlush(new Ticket(code)); // reported
        } catch (DataIntegrityViolationException e) {
            LOG.warn("left out", e);
        }
    }

    @Transactional
    public void lastAttemptThrows(Item item) {
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                catalog.check(item); // reported
                return;
            } catch (InvalidItem e) {
                if (attempt == 2) {
                    throw e;
                }
                item = new Item(item.getCode(), 1);
            }
        }
    }

    @Transactional
    public void supportingMethodInsideATransaction(Item item) {
        supporting.checkQuietly(item);
    }

    @Transactional
    public void defaultTemplateJoins(Item item) {
        try {
            template.executeWithoutResult(status -> catalog.checkPlainly(item)); // reported
        } catch (InvalidItem e) {
            LOG.warn("left out", e);
        }
    }

    /** It has a transaction because the method above opens one. */
    @Service
    public static class Supporting {
        private final Catalog catalog;

        public Supporting(Catalog catalog) {
            this.catalog = catalog;
        }

        @Transactional(propagation = Propagation.SUPPORTS)
        public void checkQuietly(Item item) {
            try {
                catalog.check(item); // reported
            } catch (InvalidItem e) {
                LOG.warn("left out", e);
            }
        }
    }
}
