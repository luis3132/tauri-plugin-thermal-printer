use serde::{Deserialize, Serialize};

/// What the printer says about itself. A field is `None` (`null` in JS) when the printer
/// did not answer that part: many generic printers only support some of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PrinterStatus {
    /// Ready to print. `false` if, for example, it has no paper or its cover is open.
    pub online: Option<bool>,
    pub paper: Option<PaperStatus>,
    pub cover_open: Option<bool>,
    /// A fault, such as a jammed cutter or an overheated head.
    pub error: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PaperStatus {
    Ok,
    /// Almost out. Printers without this sensor go straight from `Ok` to `Out`.
    Low,
    Out,
}
