//! The files of the test cases: where they are, and their formats.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `cases` | the case directory: groups, cases and the files beside them |
//! | `pictures` | the viewports of picture groups, and problems with pictures |
//! | `input_step` | `InputStep`, a line of an `.input` file |
//! | `key` | the keys that such a line names |
//! | `fixture` | `Fixture`, the content of an `.expected` file |
//! | `step_record` | what a fixture says about one input step |
//! | `control_record` | what a step says about one form control |
//! | `node_path` | nodes named by child indices, as `0/1/3` |
//! | `text` | numbers and quoted text in fixtures |

mod cases;
mod control_record;
mod fixture;
mod input_step;
mod key;
mod node_path;
mod pictures;
mod step_record;
mod text;

pub use cases::*;
pub use control_record::*;
pub use fixture::*;
pub use input_step::*;
pub use key::*;
pub use node_path::*;
pub use pictures::*;
pub use step_record::*;
