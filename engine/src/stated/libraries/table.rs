use super::super::facts::Family;

pub struct Library {
    pub job: &'static str,
    pub name: &'static str,
    pub modules: &'static [&'static str],
    pub required_by: &'static [&'static str],
}

const fn library(job: &'static str, name: &'static str, modules: &'static [&'static str]) -> Library {
    Library {
        job,
        name,
        modules,
        required_by: &[],
    }
}

const DATES: &str = "dates";
const HTTP: &str = "HTTP requests";
const VALIDATION: &str = "data validation";
const STATE: &str = "application state";
const LOGGING: &str = "logging";
const JSON: &str = "JSON";
const ARGUMENTS: &str = "command line arguments";

const SCRIPT: &[Library] = &[
    Library {
        job: DATES,
        name: "date-fns",
        modules: &["date-fns", "date-fns-tz", "@date-fns/tz"],
        required_by: &[
            "react-datepicker",
            "react-day-picker",
            "@mui/x-date-pickers/AdapterDateFns",
        ],
    },
    Library {
        job: DATES,
        name: "Day.js",
        modules: &["dayjs"],
        required_by: &["antd", "@mui/x-date-pickers/AdapterDayjs"],
    },
    Library {
        job: DATES,
        name: "Moment",
        modules: &["moment", "moment-timezone"],
        required_by: &["@mui/x-date-pickers/AdapterMoment"],
    },
    Library {
        job: DATES,
        name: "Luxon",
        modules: &["luxon"],
        required_by: &["@mui/x-date-pickers/AdapterLuxon"],
    },
    library(HTTP, "axios", &["axios"]),
    library(HTTP, "got", &["got"]),
    library(HTTP, "ky", &["ky"]),
    library(HTTP, "SuperAgent", &["superagent"]),
    library(HTTP, "node-fetch", &["node-fetch"]),
    library(
        HTTP,
        "request",
        &["request", "request-promise", "request-promise-native"],
    ),
    library(VALIDATION, "Zod", &["zod"]),
    library(VALIDATION, "Yup", &["yup"]),
    library(VALIDATION, "Joi", &["joi"]),
    library(VALIDATION, "Valibot", &["valibot"]),
    library(VALIDATION, "Superstruct", &["superstruct"]),
    library(STATE, "Redux", &["redux", "@reduxjs/toolkit"]),
    library(STATE, "Zustand", &["zustand"]),
    library(STATE, "MobX", &["mobx"]),
    library(LOGGING, "Winston", &["winston"]),
    library(LOGGING, "Pino", &["pino"]),
    library(LOGGING, "Bunyan", &["bunyan"]),
    library(LOGGING, "log4js", &["log4js"]),
];

const JAVA_TIME: &[&str] = &[
    "java.time.Instant",
    "java.time.LocalDate",
    "java.time.LocalDateTime",
    "java.time.LocalTime",
    "java.time.OffsetDateTime",
    "java.time.ZonedDateTime",
    "java.time.format",
];

const JAVA: &[Library] = &[
    library(DATES, "java.time", JAVA_TIME),
    library(DATES, "Joda-Time", &["org.joda.time"]),
    library(HTTP, "OkHttp", &["okhttp3"]),
    library(HTTP, "Apache HttpClient", &["org.apache.http", "org.apache.hc.client5"]),
    library(HTTP, "the JDK HttpClient", &["java.net.http"]),
    library(
        JSON,
        "Jackson",
        &["com.fasterxml.jackson.databind", "tools.jackson.databind"],
    ),
    library(JSON, "Gson", &["com.google.gson"]),
    library(JSON, "org.json", &["org.json"]),
];

const RUST: &[Library] = &[
    library(DATES, "chrono", &["chrono"]),
    library(DATES, "time", &["time"]),
    library(DATES, "jiff", &["jiff"]),
    library(HTTP, "reqwest", &["reqwest"]),
    library(HTTP, "ureq", &["ureq"]),
    library(HTTP, "isahc", &["isahc"]),
    library(ARGUMENTS, "clap", &["clap"]),
    library(ARGUMENTS, "structopt", &["structopt"]),
    library(ARGUMENTS, "argh", &["argh"]),
];

fn table(family: Family) -> (&'static [Library], char) {
    match family {
        Family::Script => (SCRIPT, '/'),
        Family::Java => (JAVA, '.'),
        Family::Rust => (RUST, ':'),
    }
}

pub fn imports_of(module: &str, separator: char, name: &str) -> bool {
    module
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(separator))
}

pub fn library_of(family: Family, module: &str) -> Option<&'static Library> {
    let (libraries, separator) = table(family);
    libraries
        .iter()
        .find(|library| library.modules.iter().any(|name| imports_of(module, separator, name)))
}
