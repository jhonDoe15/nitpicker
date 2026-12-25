package shop;

import jakarta.transaction.Transactional.TxType;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

/** Methods that do not take part in the caller's transaction, each said in another way. */
@Service
public class Boundaries {
    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void apart(Runnable work) {
        work.run();
    }

    @jakarta.transaction.Transactional(TxType.REQUIRES_NEW)
    public void checkApart(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional("auditTransactions")
    public void checkInAnotherDatabase(Item item) {
        if (item.getPrice() < 0) {
            throw new InvalidItem(item.getCode());
        }
    }

    @Transactional
    public void checkInside(Item item) {
        try {
            if (item.getPrice() < 0) {
                throw new InvalidItem(item.getCode());
            }
        } catch (InvalidItem e) {
            throwNothing(e);
        }
    }

    private static void throwNothing(InvalidItem cause) {
        cause.getMessage();
    }
}
