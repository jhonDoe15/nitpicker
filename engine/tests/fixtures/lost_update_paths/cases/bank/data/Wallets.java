package bank;

import jakarta.persistence.LockModeType;
import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Lock;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;

public interface Wallets extends JpaRepository<Wallet, Long> {
    Optional<Wallet> findByOwnerAndKind(String owner, String kind);

    List<Wallet> findAllByOwner(String owner);

    @Lock(LockModeType.PESSIMISTIC_WRITE)
    Optional<Wallet> findOneByOwner(String owner);

    @Query("select w.coins from Wallet w where w.owner = ?1 and w.kind = ?2")
    int coinsOf(String owner, String kind);

    @Modifying
    @Query("update Wallet w set w.coins = ?3 where w.owner = ?1 and w.kind = ?2")
    int put(String owner, String kind, int coins);
}
