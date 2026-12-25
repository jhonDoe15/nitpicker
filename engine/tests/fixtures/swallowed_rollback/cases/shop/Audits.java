package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** The interface carries the annotation. */
public interface Audits {
    @Transactional
    void audit(Item item);

    @Service
    class Strict implements Audits {
        @Override
        public void audit(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }
}
