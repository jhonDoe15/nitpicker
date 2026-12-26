package shop;

import jakarta.persistence.LockModeType;
import java.util.List;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Lock;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;

public interface Accounts extends JpaRepository<Account, Long> {
    Optional<Account> findByName(String name);

    List<Account> findByParentId(Long parent);

    void lockAccount(Long id);

    @Query("select a.credits from Account a where a.id = :id")
    int creditsOf(Long id);

    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("select a from Account a where a.id = :id")
    Optional<Account> findLocked(Long id);

    @Lock(LockModeType.PESSIMISTIC_READ)
    @Query("select a from Account a where a.id = :id")
    Optional<Account> findShared(Long id);

    @Query(value = "select * from account where id = :id for update", nativeQuery = true)
    Optional<Account> findForUpdate(Long id);

    @Modifying
    @Query("update Account a set a.credits = :credits where a.id = :id")
    int putCredits(Long id, int credits);

    @Modifying
    @Query("update Account a set a.credits = :credits where a.id = :id and a.credits >= :amount")
    int putCreditsIfEnough(Long id, int credits, int amount);

    @Modifying
    @Query("update Account a set a.credits = :credits where a.id = :id and a.credits = :old")
    int replaceCredits(Long id, int credits, int old);

    @Modifying
    @Query("update Account a set a.credits = a.credits - :amount where a.id = :id")
    int takeCredits(Long id, int amount);

    @Modifying
    @Query("update Account a set a.name = :name where a.id = :id")
    int rename(Long id, String name);
}
