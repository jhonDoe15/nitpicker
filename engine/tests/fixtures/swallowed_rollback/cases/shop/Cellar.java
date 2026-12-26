package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** A base class without the annotation: the one on the subclass does not cover its methods. */
abstract class PlainRoom {
    public void store(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }
}

@Service
@Transactional
public class Cellar extends PlainRoom {}
