package bank;

import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionTemplate;

@Service
public class Walks {
    private final Wallets wallets;
    private final Walks self;
    private final TransactionTemplate template;
    private final ConcurrentHashMap<Long, Integer> turns = new ConcurrentHashMap<>();

    public Walks(Wallets wallets, Walks self, TransactionTemplate template) {
        this.wallets = wallets;
        this.self = self;
        this.template = template;
    }

    public void eachInAStream(String owner, int amount) {
        List<Wallet> found = wallets.findAllByOwner(owner);
        found.forEach(wallet -> wallet.setCoins(wallet.getCoins() + amount)); // reported
        wallets.saveAll(found);
    }

    public void sumOfAHelper(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(less(wallet, amount)); // reported
        wallets.save(wallet);
    }

    public int returnedSum(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        int coins = wallet.add(amount); // reported
        wallets.save(wallet);
        return coins;
    }

    public void oneOfTwo(Long first, Long second, boolean isFirst, int amount) {
        Wallet wallet = isFirst ? wallets.findById(first).orElseThrow() : wallets.findById(second).orElseThrow();
        wallet.setCoins(wallet.getCoins() + amount); // reported
        wallets.save(wallet);
    }

    public void sameKeys(String owner, String kind, int amount) {
        wallets.put(owner, kind, wallets.coinsOf(owner, kind) - amount); // reported
    }

    @Transactional
    public void groupOfALockedRow(String owner, int amount) {
        Wallet wallet = wallets.findOneByOwner(owner).orElseThrow();
        wallet.getGroup().setCoins(wallet.getGroup().getCoins() + amount); // reported
    }

    @Transactional
    public void lockedByItsOwner(String owner, int amount) {
        Wallet wallet = wallets.findOneByOwner(owner).orElseThrow();
        wallet.setCoins(wallet.getCoins() + amount);
    }

    public void otherKind(String owner, int amount) {
        wallets.put(owner, "bonus", wallets.coinsOf(owner, "paid") - amount);
    }

    public void otherColumn(Long id) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setBonus(wallet.getCoins() + 1);
        wallets.save(wallet);
    }

    public void throughTheProxy(Long id, int amount) {
        self.strict(id, amount);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void strict(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(wallet.getCoins() - amount);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void templateInsideAStrictTransaction(Long id, int amount) {
        template.executeWithoutResult(status -> {
            Wallet wallet = wallets.findById(id).orElseThrow();
            wallet.setCoins(wallet.getCoins() - amount);
        });
    }

    public void oneAtATimeByKey(Long id, int amount) {
        turns.compute(id, (key, turn) -> {
            Wallet wallet = wallets.findById(id).orElseThrow();
            wallet.setCoins(wallet.getCoins() - amount);
            wallets.save(wallet);
            return amount;
        });
    }

    public void setBackAndForth(Long id, int amount) {
        Wallet wallet = wallets.findById(id).orElseThrow();
        wallet.setCoins(amount);
        wallet.setCoins(wallet.getCoins() + 1);
        wallets.save(wallet);
    }

    private int less(Wallet wallet, int amount) {
        return wallet.getCoins() - amount;
    }
}
