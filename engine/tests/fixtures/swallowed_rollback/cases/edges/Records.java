package edges;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import shop.Item;
import shop.Items;

/** A `super` call runs the method of the superclass, not what another subclass makes of it. */
public class Records {
    static class Store {
        protected final Items items;

        Store(Items items) {
            this.items = items;
        }

        public void drop(Item item) {
            items.save(item);
        }
    }

    @Service
    static class Carts extends Store {
        private static final Logger LOG = LoggerFactory.getLogger(Carts.class);

        Carts(Items items) {
            super(items);
        }

        @Transactional
        public void discard(Item item) {
            super.drop(item);
        }
    }

    @Service
    static class Products extends Store {
        private static final Logger LOG = LoggerFactory.getLogger(Products.class);

        Products(Items items) {
            super(items);
        }

        @Override
        public void drop(Item item) {
            try {
                items.saveAndFlush(item);
            } catch (RuntimeException e) {
                LOG.warn("left out", e);
            }
        }
    }
}
