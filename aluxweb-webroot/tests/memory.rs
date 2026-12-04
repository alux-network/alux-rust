//! Holds a site kept in memory to the laws: each file as its path, which is what it answers with.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_encoding::PercentAlg;
use aluxweb_encoding_plain::Encoding;
use aluxweb_webroot::{
    FilesAlg, Held, MediaTypesAlg, Unheld, WebrootAlg, WebrootHarnessAlg, WebrootPathsExt as _, webroot_laws,
};
use std::collections::BTreeSet;

/// Keeps a site in memory: each file as its path, which is what the site answers with.
#[derive(Default)]
struct Memory {
    files: BTreeSet<String>,
    entry: Option<String>,
    left: Vec<String>,
}

impl FilesAlg for Memory {
    type File = String;

    fn files_held(&self, segments: &[String]) -> Held<String> {
        let path = format!("/{}", segments.join("/"));
        if self.files.contains(&path) {
            Held::File(path)
        } else if self.files.iter().any(|file| file.starts_with(&format!("{}/", path.trim_end_matches('/')))) {
            Held::Directory
        } else {
            Held::Nothing
        }
    }
}

impl WebrootAlg for Memory {
    fn webroot_entry(&self) -> Option<Vec<String>> {
        self.entry.as_deref().and_then(|entry| self.webroot_segments(entry))
    }

    fn webroot_leaves(&self, segments: &[String]) -> bool {
        segments.first().is_some_and(|first| self.left.contains(first))
    }

    fn webroot_index(&self) -> &'static str {
        "index.html"
    }
}

impl MediaTypesAlg for Memory {
    type MediaType = &'static str;

    fn media_type_of(&self, extension: &str) -> &'static str {
        match extension {
            "html" => "text/html",
            "js" => "text/javascript",
            _ => "application/octet-stream",
        }
    }
}

impl PercentAlg for Memory {
    fn percent_encode(&self, bytes: &[u8]) -> String {
        Encoding.percent_encode(bytes)
    }

    fn percent_decode(&self, text: &str) -> Vec<u8> {
        Encoding.percent_decode(text)
    }
}

impl WebrootHarnessAlg for Memory {
    type File = String;

    fn harness_file(&mut self, path: &str) -> String {
        self.files.insert(path.to_owned());
        path.to_owned()
    }

    fn harness_entry(&mut self, path: &str) {
        self.entry = Some(path.to_owned());
    }

    fn harness_leave(&mut self, segment: &str) {
        self.left.push(segment.to_owned());
    }
}

#[test]
fn a_site_in_memory_obeys_the_webroot_laws() {
    Memory::default.check().inputs(|| MALFORMED.map(|path| Unheld(path.to_owned())).to_vec()).obeys(webroot_laws());
}

const MALFORMED: [&str; 8] =
    ["/.env", "/%2Eenv", "/../etc/passwd", "/a/%2E%2E/.env", "/a/./index.html", "/a%5Cb", "/a%00", "/%FF"];
