package office;

import java.time.LocalDateTime;
import org.springframework.data.annotation.CreatedDate;
import org.springframework.data.annotation.Id;
import org.springframework.data.mongodb.core.mapping.Document;

@Document
public class Visit {
    @Id
    private String id;
    @CreatedDate
    private LocalDateTime startedAt;

    public String getId() {
        return id;
    }

    public LocalDateTime getStartedAt() {
        return startedAt;
    }
}
