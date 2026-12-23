pub fn read_eur() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    read("PLAYDQMJ1_ROM_EUR")
}

pub fn read(variable: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let path =
        std::env::var(variable).map_err(|err| format!("{variable} must name a ROM: {err}"))?;
    std::fs::read(&path).map_err(|err| format!("{path}: {err}").into())
}
