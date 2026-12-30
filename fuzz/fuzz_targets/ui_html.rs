//! HTML parses without a panic, whatever it is.
//!
//! An input is an HTML document, as UTF-8 with invalid sequences replaced. A
//! document that parses has one line for each node in its dumps, and keeps the
//! limits of nodes and warnings. An error has a location from line and column 1
//! on.
//!
//! To seed the corpus with a small valid document, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_html
//! printf '<!DOCTYPE html>\n<html><head><title>t</title><style>p{}</style></head>\n<body class="a b"><p id=x>a &amp; <b>b</b><!-- c --></p><ul><li>d</li></ul><br><img src=" a.png" style="top: 0" width=1></body>\n</html>\n' > fuzz/corpus/ui_html/document.html
//! ```

#![no_main]

use bevy_html_ui::{
    dump, html,
    limits::{MAX_DIAGNOSTICS, MAX_NODES},
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let source = String::from_utf8_lossy(bytes);
    match html::parse(&source) {
        Ok(parsed) => {
            let tree = dump::tree(&parsed.dom);
            let nodes = parsed.dom.descendants(parsed.dom.root()).count();
            assert_eq!(tree.lines().count(), nodes);
            assert_eq!(dump::controls(&parsed.dom).lines().count(), nodes);
            assert!(nodes < MAX_NODES);
            assert!(parsed.warnings.len() <= MAX_DIAGNOSTICS);
            for (node, _) in parsed.image_sources {
                assert!(parsed.dom.attribute(node, "src").is_some());
            }
        }
        Err(error) => {
            assert!(error.location.line >= 1 && error.location.column >= 1);
        }
    }
});
