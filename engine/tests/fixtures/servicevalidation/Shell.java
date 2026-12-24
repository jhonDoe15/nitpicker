import jakarta.validation.constraints.Min;
import org.springframework.shell.standard.ShellMethod;
import org.springframework.stereotype.Component;

@Component
class Commands {
    @ShellMethod("add")
    String add(@Min(1) int number) {
        return "";
    }
}
