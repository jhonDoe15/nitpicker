package p;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

@Entity
@Table(name = "general_log", schema = "MySQL")
public class QueryLogRow {
    @Id
    Long id;
    String text;
}
