package shop;

import java.math.BigDecimal;
import java.time.Instant;
import java.time.LocalDateTime;
import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Query;

public interface Orders extends JpaRepository<Order, Long> {
    List<Order> findByPlacedAtBetween(Instant from, Instant to);

    List<Order> findByDeliverOnBetween(LocalDateTime from, LocalDateTime to);

    @Query("select sum(o.total) from Order o where o.placedAt >= :from and o.placedAt < :to")
    BigDecimal revenue(Instant from, Instant to);

    @Query("""
            select count(o)
            from Order o
            where o.placedAt >= :from
              and o.placedAt <= :to
            """)
    long countPlaced(Instant from, Instant to);
}
