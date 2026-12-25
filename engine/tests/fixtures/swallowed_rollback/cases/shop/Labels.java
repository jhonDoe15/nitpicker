package shop;

import org.springframework.context.annotation.Primary;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** Two implementations, of which only one takes part in the transaction. */
public interface Labels {
    void label(Item item);

    @Service
    class Stored implements Labels {
        @Override
        @Transactional
        public void label(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }

    @Primary
    @Service
    class Printed implements Labels {
        @Override
        public void label(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }
}
