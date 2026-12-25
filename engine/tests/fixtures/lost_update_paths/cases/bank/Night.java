package bank;

import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Service;

@Service
public class Night {
    private final Wallets wallets;

    public Night(Wallets wallets) {
        this.wallets = wallets;
    }

    @Scheduled
    public void interest() {
        for (Wallet wallet : wallets.findAllByOwner("bank")) {
            wallet.setCoins(wallet.getCoins() + 1); // reported
            wallets.save(wallet);
        }
    }

    @Scheduled
    public void onlyWrittenHere() {
        for (Wallet wallet : wallets.findAllByOwner("bank")) {
            wallet.setVisits(wallet.getVisits() + 1);
            wallets.save(wallet);
        }
    }
}
