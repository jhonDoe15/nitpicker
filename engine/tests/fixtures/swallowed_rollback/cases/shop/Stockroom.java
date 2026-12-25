package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

/** The annotation is on the base class. */
@Transactional
abstract class Room {
    public void store(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }
}

@Service
public class Stockroom extends Room {
    public void move(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @UnitOfWork
    public void count(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void moveApart(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }
}
