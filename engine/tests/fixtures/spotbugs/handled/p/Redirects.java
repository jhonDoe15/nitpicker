package p;

import org.springframework.web.bind.annotation.GetMapping;

public class Redirects {
    @GetMapping
    public String built(String url) {
        return new StringBuilder().append("redirect:").append(url).toString();
    }

    public String joined(String url) {
        return "redirect:" + url;
    }

    public String local(String url) {
        final String prefix = "redirect:";
        return prefix + url;
    }

    public String added(String url) {
        String target = "";
        target += "redirect:";
        return target + url;
    }

    public String fixed() {
        return "redirect:/home";
    }

    public String other(String url) {
        return "redirect:/x?u=" + url;
    }
}
