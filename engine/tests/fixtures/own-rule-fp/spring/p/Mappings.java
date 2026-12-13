package p;

import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestMethod;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/demo")
public class Mappings {
    @RequestMapping("/any")
    String any() {
        return "ok";
    }

    @RequestMapping(value = "/form", method = {RequestMethod.GET, RequestMethod.POST})
    String form() {
        return "ok";
    }

    @RequestMapping(value = "/head", method = RequestMethod.HEAD)
    String head() {
        return "ok";
    }

    @RequestMapping(value = "/x", method = RequestMethod.GET)
    String single() {
        return "ok";
    }

    @RequestMapping(value = "/y", method = {RequestMethod.POST})
    String singleInArray() {
        return "ok";
    }
}
