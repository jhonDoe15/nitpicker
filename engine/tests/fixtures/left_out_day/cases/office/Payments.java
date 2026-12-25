package office;

import java.sql.Timestamp;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.Date;
import java.util.List;
import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.JpaSpecificationExecutor;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;

public interface Payments extends JpaRepository<Payment, Long>, JpaSpecificationExecutor<Payment> {
    List<Payment> findByPaidAtBetween(LocalDateTime from, LocalDateTime to);

    long countByIdAndPaidAtBetween(Long id, LocalDateTime from, LocalDateTime to);

    List<Payment> findByPaidAtGreaterThanEqualAndPaidAtLessThanEqual(LocalDateTime from, LocalDateTime to);

    List<Payment> findByPaidAtGreaterThanEqualAndPaidAtLessThan(LocalDateTime from, LocalDateTime to);

    List<Payment> findByPaidAtAfterAndPaidAtBefore(LocalDateTime from, LocalDateTime to);

    List<Payment> findByPaidAtLessThanEqual(LocalDateTime moment);

    List<Payment> findByPaidAtLessThanEqualAndMeetingAtGreaterThanEqual(LocalDateTime last, LocalDateTime first);

    void deleteByPaidAtLessThanEqual(LocalDateTime moment);

    List<Payment> findByBookedAtBetween(Instant from, Instant to);

    List<Payment> findByRefundedAtBetween(Timestamp from, Timestamp to);

    List<Payment> findByPrintedAtBetween(Date from, Date to);

    List<Payment> findByPrintedOnBetween(Date from, Date to);

    List<Payment> findByPaidAtNotBetween(LocalDateTime from, LocalDateTime to);

    List<Payment> findByDueAtBetween(LocalDateTime from, LocalDateTime to);

    List<Payment> findByClosedAtBetween(LocalDateTime from, LocalDateTime to);

    List<Payment> findByMeetingAtBetween(LocalDateTime from, LocalDateTime to);

    List<Payment> findByValueDayBetween(LocalDate from, LocalDate to);

    @Query("select p from Payment p where p.paidAt between :from and :to order by p.id")
    List<Payment> between(@Param("from") LocalDateTime start, @Param("to") LocalDateTime end);

    @Query("select p from Payment p where p.paidAt >= :from and p.paidAt <= :to")
    List<Payment> upTo(LocalDateTime from, LocalDateTime to);

    @Query("select count(p) from Payment p where p.paidAt >= ?1 and ?2 >= p.paidAt")
    long countInside(LocalDateTime from, LocalDateTime to);

    @Query(value = "select * from payment where paid_at between :from and :to", nativeQuery = true)
    List<Payment> nativeBetween(LocalDateTime from, LocalDateTime to);

    @Query("select p from Payment p where p.paidAt >= :from and p.paidAt < :to")
    List<Payment> before(LocalDateTime from, LocalDateTime to);

    @Query("select p from Payment p where p.paidAt >= :first and p.paidAt <= :endExclusive")
    List<Payment> namedOpenEnd(@Param("first") LocalDateTime from, @Param("endExclusive") LocalDateTime to);

    @Query("select p from Payment p where cast(p.paidAt as date) between :from and :to")
    List<Payment> onDays(LocalDateTime from, LocalDateTime to);

    @Query(value = "select * from payment where date(paid_at) >= :from and date(paid_at) <= :to", nativeQuery = true)
    List<Payment> onNativeDays(LocalDateTime from, LocalDateTime to);

    @Query(value = "select * from payment where paid_at between :from and :to + interval '1 day'", nativeQuery = true)
    List<Payment> withTheNextDay(LocalDateTime from, LocalDateTime to);
}
