const TIME: [(&str, f64); 5] = [("ms", 1.0), ("s", 1e3), ("m", 6e4), ("h", 3.6e6), ("d", 8.64e7)];
const SIZE: [(&str, f64); 4] = [("b", 1.0), ("kb", 1024.0), ("mb", 1_048_576.0), ("gb", 1_073_741_824.0)];

fn amount(written: &str, units: &[(&str, f64)]) -> Option<f64> {
    units.iter().find_map(|(unit, scale)| {
        let amount = written.strip_suffix(unit)?;
        amount.parse::<u64>().ok().map(|amount| amount as f64 * scale)
    })
}

fn iso_duration(written: &str) -> Option<f64> {
    let time = written.strip_prefix("pt")?;
    let mut total = 0.0;
    let mut digits = String::new();
    for character in time.chars() {
        if character.is_ascii_digit() {
            digits.push(character);
            continue;
        }
        let unit = character.to_string();
        let (_, scale) = TIME.iter().find(|(name, _)| *name == unit)?;
        total += digits.parse::<f64>().ok()? * scale;
        digits.clear();
    }
    digits.is_empty().then_some(total)
}

pub fn meaning(written: &str) -> String {
    let folded = written.trim().to_ascii_lowercase();
    match folded.as_str() {
        "true" | "on" | "yes" => return "true".to_string(),
        "false" | "off" | "no" => return "false".to_string(),
        _ => {}
    }
    let number = folded.replace('_', "").parse().ok();
    let value = number
        .or_else(|| amount(&folded, &TIME))
        .or_else(|| amount(&folded, &SIZE))
        .or_else(|| iso_duration(&folded));
    match value {
        Some(value) => value.to_string(),
        None => {
            let words = folded.split(',').map(|item| item.trim().replace(['-', '_'], ""));
            words.collect::<Vec<_>>().join(",")
        }
    }
}
