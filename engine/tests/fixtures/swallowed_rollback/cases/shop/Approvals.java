package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** One implementation, which carries the annotation. */
public interface Approvals {
    void approve(Item item);

    @Service
    class Strict implements Approvals {
        @Override
        @Transactional
        public void approve(Item item) {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        }
    }
}
