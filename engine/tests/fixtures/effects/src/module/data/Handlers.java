package data;

import org.springframework.security.access.prepost.PreAuthorize;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class Handlers {
    @GetMapping("/secured/1")
    @PreAuthorize("hasRole('USER')")
    public String secured1() {
        return "1";
    }

    @GetMapping("/secured/2")
    @PreAuthorize("hasRole('USER')")
    public String secured2() {
        return "2";
    }

    @GetMapping("/secured/3")
    @PreAuthorize("hasRole('USER')")
    public String secured3() {
        return "3";
    }

    @GetMapping("/secured/4")
    @PreAuthorize("hasRole('USER')")
    public String secured4() {
        return "4";
    }

    @GetMapping("/secured/5")
    @PreAuthorize("hasRole('USER')")
    public String secured5() {
        return "5";
    }

    @GetMapping("/secured/6")
    @PreAuthorize("hasRole('USER')")
    public String secured6() {
        return "6";
    }

    @GetMapping("/secured/7")
    @PreAuthorize("hasRole('USER')")
    public String secured7() {
        return "7";
    }

    @GetMapping("/secured/8")
    @PreAuthorize("hasRole('USER')")
    public String secured8() {
        return "8";
    }

    @GetMapping("/secured/9")
    @PreAuthorize("hasRole('USER')")
    public String secured9() {
        return "9";
    }

    @GetMapping("/open")
    public String open() {
        return "open";
    }
}
