package office;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import shop.Catalog;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** One service with a class-level transaction, optional steps and a race on a unique code. */
@Service
@Transactional
public class Reservations {
    private static final Logger LOG = LoggerFactory.getLogger(Reservations.class);
    private static final int ATTEMPTS = 3;

    private final Items items;
    private final Catalog catalog;

    public Reservations(Items items, Catalog catalog) {
        this.items = items;
        this.catalog = catalog;
    }

    /** The announcement is optional, but it can undo the reservation. */
    public Item reserve(Item item) {
        Item saved = items.findByCode(item.getCode()).orElseGet(() -> items.save(item));
        try {
            catalog.announce(saved); // reported
        } catch (Exception e) {
            LOG.warn("Could not announce {}, it can be sent again later", saved.getCode(), e);
        }
        return saved;
    }

    /** The loser of the race is meant to get the winner's row. */
    public Item reserveOnce(Item item) {
        try {
            return items.saveAndFlush(item); // reported
        } catch (DataIntegrityViolationException e) {
            LOG.debug("{} was reserved at the same time", item.getCode());
        }
        return items.findByCode(item.getCode()).orElse(null);
    }

    /** The same race without a transaction around it: every call commits on its own. */
    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public Item reserveApart(Item item) {
        try {
            return items.saveAndFlush(item);
        } catch (DataIntegrityViolationException e) {
            return items.findByCode(item.getCode()).orElseThrow(() -> e);
        }
    }

    /** Each attempt has a new transaction. */
    @Transactional(propagation = Propagation.NEVER)
    public boolean reserveWithRetries(Item item) {
        for (int attempt = 1; attempt <= ATTEMPTS; attempt++) {
            try {
                catalog.add(item);
                return true;
            } catch (DataIntegrityViolationException e) {
                LOG.info("attempt {} of {} failed", attempt, ATTEMPTS);
            }
        }
        return false;
    }

    /** The failure is recorded and goes on to the caller. */
    public void confirm(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            LOG.error("{} cannot be confirmed", item.getCode());
            throw e;
        }
        items.save(item);
    }

    @Transactional(readOnly = true)
    public String describe(String code) {
        try {
            return "price " + catalog.require(code).getPrice(); // reported
        } catch (InvalidItem e) {
            return "unknown";
        }
    }
}
