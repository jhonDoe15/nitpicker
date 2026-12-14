package p;

import java.net.URI;
import javax.servlet.http.HttpServletRequest;
import scala.Option;
import scala.collection.Seq;
import scala.io.BufferedSource;
import scala.io.Codec;
import scala.io.Source;
import scala.io.Source$;
import scala.sys.process.Process$;
import scala.sys.process.ProcessBuilder;

// Scala's Source, Process and string-to-process conversions, called the way scalac compiles them: through the
// MODULE$ of the companion class or of the package object.
public class Sc {
    BufferedSource read(HttpServletRequest request, Codec codec) {
        Source$.MODULE$.fromFile(request.getParameter("a"), "UTF-8");
        return Source$.MODULE$.fromFile(request.getParameter("b"), codec);
    }

    BufferedSource readUnknown(String path, URI uri, Codec codec) {
        Source$.MODULE$.fromFile(uri, codec);
        return Source$.MODULE$.fromFile(path, codec);
    }

    BufferedSource readConstant(Codec codec) {
        return Source$.MODULE$.fromFile("/etc/hosts", codec);
    }

    BufferedSource readForwarder(HttpServletRequest request, Codec codec) {
        return Source.fromFile(request.getParameter("a"), codec);
    }

    BufferedSource readOther(HttpServletRequest request, Codec codec) {
        return Source$.MODULE$.fromURL(request.getParameter("a"), codec);
    }

    ProcessBuilder run(HttpServletRequest request, Seq<String> arguments) {
        Process$.MODULE$.apply(request.getParameter("c"));
        return Process$.MODULE$.apply(request.getParameter("e"), arguments);
    }

    ProcessBuilder runUnknown(String command, Option<java.io.File> directory, Seq<String> environment) {
        Process$.MODULE$.apply(command, directory, environment);
        return Process$.MODULE$.apply(command);
    }

    ProcessBuilder runEnvironment(Seq<String> environment) {
        return Process$.MODULE$.apply("ls", (Option<java.io.File>) null, environment);
    }

    ProcessBuilder runConstant() {
        return Process$.MODULE$.apply("ls");
    }

    ProcessBuilder converted(HttpServletRequest request, Seq<String> command, java.lang.ProcessBuilder builder) {
        scala.sys.process.package$.MODULE$.stringSeqToProcess(command);
        scala.sys.process.package$.MODULE$.builderToProcess(builder);
        return scala.sys.process.package$.MODULE$.stringToProcess(request.getParameter("c"));
    }
}
