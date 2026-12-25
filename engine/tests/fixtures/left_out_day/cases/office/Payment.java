package office;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Temporal;
import jakarta.persistence.TemporalType;
import java.sql.Timestamp;
import java.time.Instant;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.Date;
import org.hibernate.annotations.CreationTimestamp;

@Entity
public class Payment {
    @Id
    private Long id;
    @CreationTimestamp
    private LocalDateTime paidAt;
    private Instant bookedAt;
    private Timestamp refundedAt = new Timestamp(System.currentTimeMillis());
    private LocalDateTime dueAt;
    private LocalDateTime closedAt;
    private LocalDateTime meetingAt;
    private LocalDate valueDay;
    private Date printedAt = new Date();
    @Temporal(TemporalType.DATE)
    private Date printedOn = new Date();

    public Long getId() {
        return id;
    }

    public LocalDateTime getPaidAt() {
        return paidAt;
    }

    public Instant getBookedAt() {
        return bookedAt;
    }

    public void setBookedAt(Instant bookedAt) {
        this.bookedAt = bookedAt;
    }

    public Timestamp getRefundedAt() {
        return refundedAt;
    }

    public LocalDateTime getDueAt() {
        return dueAt;
    }

    public void setDueAt(LocalDateTime dueAt) {
        this.dueAt = dueAt;
    }

    public LocalDateTime getClosedAt() {
        return closedAt;
    }

    public void setClosedAt(LocalDateTime closedAt) {
        this.closedAt = closedAt;
    }

    public LocalDateTime getMeetingAt() {
        return meetingAt;
    }

    public void setMeetingAt(LocalDateTime meetingAt) {
        this.meetingAt = meetingAt;
    }

    public Date getPrintedAt() {
        return printedAt;
    }

    public Date getPrintedOn() {
        return printedOn;
    }

    public LocalDate getValueDay() {
        return valueDay;
    }

    public void setValueDay(LocalDate valueDay) {
        this.valueDay = valueDay;
    }
}
