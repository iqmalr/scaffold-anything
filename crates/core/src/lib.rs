mod config;
mod error;
mod options;
mod registry;
mod render;
mod resolve;

pub use config::{Code, Config, Issue, RawConfig, RawStack, Stack};
pub use error::Error;
pub use options::{Choice, Options, options};
pub use registry::{Combination, Status, Values, supported};
pub use render::{File, generate, template_version};
pub use resolve::{parse, resolve};

use include_dir::{Dir, include_dir};

pub(crate) static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../templates");
