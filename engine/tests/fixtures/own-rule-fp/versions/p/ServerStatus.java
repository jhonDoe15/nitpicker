package p;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import jakarta.persistence.Table;

@Entity
@Table(name = "global_status", schema = "performance_schema")
public class ServerStatus {
    @Id
    String variableName;
    String variableValue;
}
