//! Rich-text styling: the style sheets and style deltas a markdown
//! flavoured text layer resolves selectors through, plus the length
//! specs those deltas are expressed in.
//!
//! Only the *styling* half of rich text lives here — plain data, no
//! shaping. Parsing, reducing, shaping and drawing a rich run belong
//! to the consuming crate's text layer, which reads these types.

pub mod length;
pub mod style;

pub use length::*;
pub use style::*;
