package p;

import org.springframework.beans.factory.BeanFactory;
import org.springframework.beans.factory.BeanFactoryAware;
import org.springframework.context.ApplicationContext;
import org.springframework.context.ApplicationContextAware;

public class Listeners {
    static class ReportListener implements ApplicationContextAware {
        private ApplicationContext context;

        void onReady(ApplicationContext other) {
            if (!other.equals(this.context)) {
                return;
            }
        }

        public void setApplicationContext(ApplicationContext context) {
            this.context = context;
        }
    }

    static class Holder {
        private final BeanFactory factory;

        Holder(BeanFactory factory) {
            this.factory = factory;
        }
    }

    static class Locator implements ApplicationContextAware {
        static ApplicationContext ctx;

        static <T> T get(Class<T> type) {
            return ctx.getBean(type);
        }

        public void setApplicationContext(ApplicationContext context) {
            ctx = context;
        }
    }

    static class FactoryLocator implements BeanFactoryAware {
        private BeanFactory factory;

        Object find() {
            return factory.getBean("name");
        }

        public void setBeanFactory(BeanFactory factory) {
            this.factory = factory;
        }
    }

    static class ContextHolder implements ApplicationContextAware {
        private static ApplicationContext context;

        static ApplicationContext context() {
            return context;
        }

        public void setApplicationContext(ApplicationContext context) {
            ContextHolder.context = context;
        }
    }
}
