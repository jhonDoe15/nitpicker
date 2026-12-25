package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Strict {
    private final Accounts accounts;

    public Strict(Accounts accounts) {
        this.accounts = accounts;
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void joined(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount); // reported
    }
}
