package setups.primary;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.context.annotation.Primary;
import org.springframework.orm.jpa.JpaTransactionManager;
import org.springframework.stereotype.Service;
import org.springframework.transaction.PlatformTransactionManager;
import org.springframework.transaction.annotation.Transactional;

/** The primary manager has a name of its own, and another one is called `transactionManager`. */
@Configuration
public class Setup {
    @Bean
    @Primary
    PlatformTransactionManager shopTransactions() {
        return new JpaTransactionManager(null);
    }

    @Bean
    PlatformTransactionManager transactionManager() {
        return new JpaTransactionManager(null);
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
