package bank;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class PaymentsOfTheBank implements Payments {
    private final Wallets wallets;

    public PaymentsOfTheBank(Wallets wallets) {
        this.wallets = wallets;
    }

    @Override
    @Transactional
    public void pay(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(wallet.getCoins() - amount); // reported
    }

    @Override
    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void payStrictly(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(wallet.getCoins() - amount);
    }

    @Override
    @Transactional
    public void payUnderALock(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(wallet.getCoins() - amount);
    }
}
