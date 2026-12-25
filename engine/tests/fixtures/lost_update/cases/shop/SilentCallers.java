package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class SilentCallers {
    private final Accounts accounts;
    private final Till till;

    public SilentCallers(Accounts accounts, Till till) {
        this.accounts = accounts;
        this.till = till;
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void serializableAroundAnotherBean(Long id, int amount) {
        till.takeInTheTransactionOfTheCaller(id, amount);
    }

    public void neverWrittenBecauseTheProxyIsSkipped(Long id, int amount) {
        changeWithoutSaving(id, amount);
    }

    @Transactional
    private void changeWithoutSaving(Long id, int amount) {
        Account account = accounts.findById(id).orElseThrow();
        account.setCredits(account.getCredits() - amount);
    }
}
