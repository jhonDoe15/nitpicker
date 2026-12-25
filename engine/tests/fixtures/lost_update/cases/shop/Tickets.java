package shop;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;

public interface Tickets extends JpaRepository<Ticket, Long> {
    @Modifying
    @Query("update Ticket t set t.credits = :credits where t.id = :id")
    int putCredits(Long id, int credits);
}
