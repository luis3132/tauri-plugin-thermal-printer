/// Looks up the value of an option among the accepted ones, ignoring case.
///
/// An unknown value is an error that lists the accepted ones. Falling back to a
/// default would hide typos: the ticket would print, but not as it was asked.
pub fn parse_choice<T: Copy>(
    option: &str,
    value: &str,
    choices: &[(&str, T)],
) -> Result<T, String> {
    choices
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(value))
        .map(|(_, choice)| *choice)
        .ok_or_else(|| {
            let accepted: Vec<String> = choices
                .iter()
                .map(|(name, _)| format!("'{name}'"))
                .collect();
            format!(
                "Invalid {option} '{value}': expected one of {}",
                accepted.join(", ")
            )
        })
}
