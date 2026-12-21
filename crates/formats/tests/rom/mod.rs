pub fn read_eur() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let path = std::env::var("PLAYDQMJ1_ROM_EUR")
        .map_err(|err| format!("PLAYDQMJ1_ROM_EUR must name a EUR ROM: {err}"))?;
    std::fs::read(&path).map_err(|err| format!("{path}: {err}").into())
}
