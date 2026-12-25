package settings;

import jakarta.annotation.PostConstruct;
import jakarta.persistence.EntityManager;
import jakarta.persistence.LockTimeoutException;
import jakarta.persistence.PersistenceException;
import jakarta.persistence.QueryTimeoutException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.BeanFactory;
import org.springframework.beans.factory.InitializingBean;
import org.springframework.beans.factory.annotation.Qualifier;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Primary;
import org.springframework.dao.DataAccessException;
import org.springframework.data.jpa.repository.config.EnableJpaRepositories;
import org.springframework.orm.jpa.JpaTransactionManager;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.TransactionStatus;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;
import org.springframework.transaction.support.TransactionOperations;
import org.springframework.transaction.support.TransactionTemplate;
import settings.billing.Bill;
import settings.billing.Bills;
import shop.Catalog;
import shop.InvalidItem;
import shop.Item;

/** Which transaction a call belongs to, and whether there is one. */
@Service
public class Settings {
    private static final Logger LOG = LoggerFactory.getLogger(Settings.class);

    private final Catalog catalog;
    private final Bills bills;
    private final EntityManager entities;
    private final PlatformTransactionManager transactions;
    private final TransactionTemplate billing;
    private final Engines engines;

    public Settings(
            Catalog catalog,
            Bills bills,
            EntityManager entities,
            PlatformTransactionManager transactions,
            @Qualifier("billingTransactions") PlatformTransactionManager billing,
            Engines engines) {
        this.catalog = catalog;
        this.bills = bills;
        this.entities = entities;
        this.transactions = transactions;
        this.billing = new TransactionTemplate(billing);
        this.engines = engines;
    }

    @Configuration
    @EnableJpaRepositories(basePackages = "settings.billing", transactionManagerRef = "billingTransactions")
    static class Stores {
        @Bean
        @Primary
        PlatformTransactionManager transactionManager() {
            return new JpaTransactionManager(null);
        }

        @Bean
        PlatformTransactionManager billingTransactions() {
            return new JpaTransactionManager(null);
        }
    }

    interface Engines {
        BeanFactory other(String name);
    }

    @Transactional
    public void repositoryOfAnotherManager() {
        try {
            bills.saveAndFlush(new Bill());
        } catch (DataAccessException e) {
            LOG.warn("not billed", e);
        }
    }

    @Transactional("billingTransactions")
    public void repositoryOfTheSameManager() {
        try {
            bills.saveAndFlush(new Bill()); // reported
        } catch (DataAccessException e) {
            LOG.warn("not billed", e);
        }
    }

    public void templateOfAnotherManager(Item item) {
        billing.executeWithoutResult(status -> {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        });
    }

    public void noTransactionAtAll(Item item) {
        TransactionOperations.withoutTransaction().executeWithoutResult(status -> {
            try {
                catalog.check(item);
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        });
    }

    @Transactional
    public void beanOfAnotherContext(Item item) {
        try {
            engines.other("east").getBean(Catalog.class).check(item);
        } catch (InvalidItem e) {
            LOG.warn("not valid", e);
        }
    }

    @Transactional
    public void backToASavepoint(Item item) {
        TransactionStatus status = TransactionAspectSupport.currentTransactionStatus();
        Object before = status.createSavepoint();
        try {
            catalog.check(item);
        } catch (InvalidItem e) {
            status.rollbackToSavepoint(before);
        }
    }

    @Transactional
    public void openedByHand(Item item) {
        TransactionStatus own = transactions.getTransaction(null);
        try {
            catalog.check(item);
            transactions.commit(own);
        } catch (InvalidItem e) {
            transactions.rollback(own);
        }
    }

    @Transactional
    public void lockNotFree() {
        try {
            entities.createQuery("update Item i set i.price = 1").executeUpdate();
        } catch (LockTimeoutException e) {
            LOG.warn("locked", e);
        }
    }

    @Transactional
    public void queryTooSlow() {
        try {
            entities.flush();
        } catch (QueryTimeoutException e) {
            LOG.warn("too slow", e);
        }
    }

    @Transactional
    public void queryFailed() {
        try {
            entities.createQuery("update Item i set i.price = 1").executeUpdate(); // reported
        } catch (PersistenceException e) {
            LOG.warn("not changed", e);
        }
    }

    /** Spring calls these on the object itself, before the proxy exists. */
    @Service
    @Transactional
    static class AtStart implements InitializingBean {
        private final Catalog catalog;

        AtStart(Catalog catalog) {
            this.catalog = catalog;
        }

        @PostConstruct
        public void prepare() {
            try {
                catalog.check(new Item("first", 1));
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }

        @Override
        public void afterPropertiesSet() {
            try {
                catalog.check(new Item("second", 2));
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }
    }

    @Service
    static class Hidden {
        @Transactional
        void keep(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }

        /** The Spring of these cases reads the annotation of `jakarta.transaction` instead. */
        @javax.transaction.Transactional
        public void keepAsBefore(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }

    @Service
    static class CallsHidden {
        private final Hidden hidden;

        CallsHidden(Hidden hidden) {
            this.hidden = hidden;
        }

        @Transactional
        public void olderAnnotation(Item item) {
            try {
                hidden.keepAsBefore(item);
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }

        @Transactional
        public void methodNotPublic(Item item) {
            try {
                hidden.keep(item);
            } catch (InvalidItem e) {
                LOG.warn("not valid", e);
            }
        }
    }
}
