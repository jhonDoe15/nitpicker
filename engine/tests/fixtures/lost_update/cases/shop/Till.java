package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Till {
    private final Accounts accounts;

    public Till(Accounts accounts) {
        this.accounts = accounts;
    }

    @Transactional
    public void takeInTheTransactionOfTheCaller(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }
}
