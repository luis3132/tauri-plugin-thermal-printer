//! Checks the example tickets in `docs/examples`: each one must be a valid print job,
//! be listed in `docs/examples/README.md`, and have an up-to-date preview.
//!
//! To create or refresh the previews after changing an example or the plugin:
//!
//! ```sh
//! UPDATE_PREVIEWS=1 cargo test examples
//! ```

use super::preview::render_svg;
use crate::models::print_job_request::PrintJobRequest;
use crate::process::process_print::ProcessPrint;
use std::fs;
use std::path::Path;

#[test]
fn examples_print_and_their_previews_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/examples");
    if !dir.exists() {
        // The docs are not part of the package published on crates.io.
        return;
    }
    let update = std::env::var_os("UPDATE_PREVIEWS").is_some();
    let index = fs::read_to_string(dir.join("README.md")).unwrap_or_default();

    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("docs/examples can be read")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect();
    names.sort();
    assert!(!names.is_empty(), "docs/examples has no examples");

    let mut problems = Vec::new();
    for name in &names {
        if let Err(problem) = check_example(&dir, name, &index, update) {
            problems.push(format!("{name}.json: {problem}"));
        }
    }
    assert!(
        problems.is_empty(),
        "\n{}\n\nIf you changed an example or how tickets are generated, refresh the previews \
         with:\n  UPDATE_PREVIEWS=1 cargo test examples\n",
        problems.join("\n")
    );
}

fn check_example(dir: &Path, name: &str, index: &str, update: bool) -> Result<(), String> {
    let json = fs::read_to_string(dir.join(format!("{name}.json"))).map_err(|e| e.to_string())?;

    let value: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| format!("invalid JSON: {e}"))?;
    for field in ["title", "description"] {
        if value[field].as_str().is_none_or(str::is_empty) {
            return Err(format!("needs a \"{field}\" saying what the ticket is for"));
        }
    }

    let job: PrintJobRequest =
        serde_json::from_value(value).map_err(|e| format!("not a print job: {e}"))?;
    let bytes = ProcessPrint::new()
        .generate_document(&job)
        .map_err(|e| format!("the plugin rejects it: {e}"))?;

    if !index.contains(&format!("({name}.json)")) {
        return Err("is not linked from docs/examples/README.md".into());
    }

    let svg = render_svg(
        &bytes,
        job.paper_size.pixels_width() as u32,
        job.options.encode.encoding(),
    );
    let preview = dir.join("previews").join(format!("{name}.svg"));
    if update {
        fs::create_dir_all(preview.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&preview, svg).map_err(|e| e.to_string())?;
        return Ok(());
    }
    // Git may check the file out with Windows line endings.
    let current = fs::read_to_string(&preview)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if current != svg {
        return Err(format!("previews/{name}.svg is missing or out of date"));
    }
    Ok(())
}
