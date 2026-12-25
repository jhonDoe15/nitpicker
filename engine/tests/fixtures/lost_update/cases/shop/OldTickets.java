package shop;

import org.springframework.data.jpa.repository.JpaRepository;

public interface OldTickets extends JpaRepository<OldTicket, Long> {}
