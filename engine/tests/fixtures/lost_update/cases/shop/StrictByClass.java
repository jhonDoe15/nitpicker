package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
@Transactional(isolation = Isolation.SERIALIZABLE)
public class StrictByClass {
    private final Accounts accounts;

    public StrictByClass(Accounts accounts) {
        this.accounts = accounts;
    }

    public void levelOfTheClass(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }

    @Transactional
    public void methodAnnotationWinsOverTheClass(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
    }
}
