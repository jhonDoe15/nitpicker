package setups.lenient;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Primary;
import org.springframework.orm.jpa.JpaTransactionManager;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.annotation.Transactional;

/** A call that joined a transaction does not mark it when it fails. */
@Configuration
public class Setup {
    @Bean
    @Primary
    PlatformTransactionManager shopTransactions() {
        JpaTransactionManager manager = new JpaTransactionManager(null);
        manager.setGlobalRollbackOnParticipationFailure(false);
        return manager;
    }

    @Service
    static class Inner {
        @Transactional
        public void usual() {
            throw new IllegalStateException("usual");
        }

        @Transactional("transactionManager")
        public void named() {
            throw new IllegalStateException("named");
        }
    }

    @Service
    static class Outer {
        private final Inner inner;

        Outer(Inner inner) {
            this.inner = inner;
        }

        @Transactional
        public void usualToNamed() {
            try {
                inner.named();
            } catch (IllegalStateException e) {
                System.out.println("caught");
            }
        }

        @Transactional("shopTransactions")
        public void primaryByItsName() {
            try {
                inner.usual();
            } catch (IllegalStateException e) {
                System.out.println("caught");
            }
        }

        @Transactional("transactionManager")
        public void bothNamed() {
            try {
                inner.named();
            } catch (IllegalStateException e) {
                System.out.println("caught");
            }
        }
    }
}
