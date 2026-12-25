package refs;

import jakarta.persistence.EntityManager;
import jakarta.persistence.EntityManagerFactory;
import jakarta.persistence.PersistenceException;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataAccessException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.client.RestClientException;
import org.springframework.web.client.RestTemplate;
import shop.Catalog;
import shop.InvalidItem;
import shop.Item;
import shop.Items;

/** What a method reference runs, and what a library can throw. */
@Service
public class Refs {
    private static final Logger LOG = LoggerFactory.getLogger(Refs.class);

    private final Catalog catalog;
    private final Lookups lookups;
    private final EntityManager entities;
    private final EntityManagerFactory factory;

    public Refs(Catalog catalog, Lookups lookups, EntityManager entities, EntityManagerFactory factory) {
        this.catalog = catalog;
        this.lookups = lookups;
        this.entities = entities;
        this.factory = factory;
    }

    static class Missing extends RuntimeException {}

    @Service
    static class Lookups {
        private final Items items;
        private final RestTemplate http;

        Lookups(Items items, RestTemplate http) {
            this.items = items;
            this.http = http;
        }

        @Transactional
        public Item require(String code) {
            return items.findByCode(code).orElseThrow(Missing::new);
        }

        @Transactional
        public void announce(Item item) {
            items.findByCode(item.getCode());
            http.postForLocation("http://localhost:1/items", item.getCode());
        }
    }

    public void importAll(List<Item> all) {
        all.forEach(this::importOne);
    }

    /** Only the object itself refers to it, so no proxy opens a transaction. */
    @Transactional
    public void importOne(Item item) {
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }

    public void addAll(List<Item> all) {
        for (Item item : all) {
            addOne(item);
        }
    }

    /** The object calls it itself, and another bean refers to it. */
    @Transactional
    public void addOne(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }

    @Service
    static class Importer {
        private final Refs refs;

        Importer(Refs refs) {
            this.refs = refs;
        }

        public void run(List<Item> all) {
            all.forEach(refs::addOne);
        }
    }

    @Transactional
    public void constructorReference(String code) {
        try {
            lookups.require(code); // reported
        } catch (Missing e) {
            LOG.warn("not there", e);
        }
    }

    @Transactional
    public void remoteCallIsNoData(Item item) {
        try {
            lookups.announce(item);
        } catch (DataAccessException e) {
            LOG.warn("not read", e);
        }
    }

    @Transactional
    public void remoteCallFailed(Item item) {
        try {
            lookups.announce(item); // reported
        } catch (RestClientException e) {
            LOG.warn("not announced", e);
        }
    }

    @Transactional
    public void ownEntityManager(Item item) {
        EntityManager own = factory.createEntityManager();
        try {
            own.persist(item);
            own.flush();
        } catch (PersistenceException e) {
            LOG.warn("not kept", e);
        }
    }

    @Transactional
    public void ownEntityManagerInAHelper(Item item) {
        try {
            flush(factory.createEntityManager());
        } catch (PersistenceException e) {
            LOG.warn("not kept", e);
        }
    }

    private void flush(EntityManager own) {
        own.flush();
    }

    @Transactional
    public void entityManagerOfTheTransaction(Item item) {
        try {
            entities.flush(); // reported
        } catch (PersistenceException e) {
            LOG.warn("not kept", e);
        }
    }
}
