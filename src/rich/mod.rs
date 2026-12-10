//! Rich-text styling: the style sheets and style deltas a markdown
//! flavoured text layer resolves selectors through, plus the length
//! specs those deltas are expressed in.
//!
//! These types are plain data with no shaping or drawing. Parsing,
//! reducing, shaping and drawing a rich run belong to the consuming
//! text layer, which reads them. The default sheet follows the classic
//! markdown style-sheet tradition.

pub mod length;
pub mod sheet;
pub mod style;

pub use length::*;
pub use sheet::*;
pub use style::*;
