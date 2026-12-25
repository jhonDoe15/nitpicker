package shop;

import jakarta.persistence.LockModeType;
import java.util.Optional;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Lock;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;

public interface Members extends JpaRepository<Member, Long> {
    Optional<Member> findByTeam(Long team);

    @Query("select m.points from Member m where m.id = :id")
    int pointsOf(Long id);

    @Lock(LockModeType.PESSIMISTIC_WRITE)
    @Query("select m from Member m where m.id = :id")
    Optional<Member> findHeld(Long id);

    @Modifying
    @Query("update Member m set m.name = 'paid' where m.id = :id and m.name = 'new'")
    int claim(Long id);
}
