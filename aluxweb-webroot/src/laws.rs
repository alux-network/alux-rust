use crate::{Asked, FilesAlg, MediaTypesAlg, WebrootAlg, WebrootAnswer, WebrootExt};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_encoding::PercentAlg;
use anyhow::{Result, ensure};
use core::fmt::Debug;

/// A path no site holds, written as a request asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unheld(pub String);

/// Fills a site for a law.
pub trait WebrootHarnessAlg {
    /// A file, as the site answers with it.
    type File;

    /// Puts a file at the path, its directories with it, returning the file the site holds there.
    fn harness_file(&mut self, path: &str) -> Self::File;

    /// Makes the site a single-page app whose entry point is at the path.
    fn harness_entry(&mut self, path: &str);

    /// Leaves every path beneath the segment to whatever the site is composed with.
    fn harness_leave(&mut self, segment: &str);
}

/// What every interpreter of a site that a harness can fill must do.
#[ext(name = WebrootLaws, defunc(via = laws))]
pub impl<This, File, MediaType> This
where
    This: FilesAlg<File = File>
        + WebrootAlg
        + MediaTypesAlg<MediaType = MediaType>
        + PercentAlg
        + WebrootHarnessAlg<File = File>,
    File: PartialEq + Debug,
    MediaType: PartialEq + Debug,
{
    /// A file is answered as itself, as the media type its name says, by any path that decodes
    /// to it; a directory with its `index.html`.
    fn files_answer_as_themselves(&mut self) -> Result<()> {
        let found = |file, media_type| WebrootAnswer::Found { file, media_type };
        let index = self.harness_file("/index.html");
        let docs = self.harness_file("/docs/index.html");
        let script = self.harness_file("/assets/app.js");
        ensure!(
            self.webroot_answer(&reading("/assets/app.js")) == found(script, self.media_type_of("js")),
            "/assets/app.js is not itself"
        );
        let script = self.harness_file("/assets/app.js");
        ensure!(
            self.webroot_answer(&reading("/assets/%61pp.js")) == found(script, self.media_type_of("js")),
            "an escaped path is not its file"
        );
        ensure!(self.webroot_answer(&reading("/")) == found(index, self.media_type_of("html")), "/ is not its index");
        let html = self.media_type_of("html");
        ensure!(self.webroot_answer(&reading("/docs")) == found(docs, html), "a directory is not its index");
        let docs = self.harness_file("/docs/index.html");
        ensure!(
            self.webroot_answer(&reading("//docs/")) == found(docs, self.media_type_of("html")),
            "empty segments count"
        );
        Ok(())
    }

    /// No site holds a path with a segment beginning with a dot, a backslash, or a nul, however
    /// it is escaped, nor one that is not UTF-8 once decoded: such a path, asked next to a site
    /// holding `/.env` and `/a/index.html`, is malformed.
    fn paths_no_site_holds_are_malformed(&mut self, Unheld(path): &Unheld) -> Result<()> {
        self.harness_file("/.env");
        self.harness_file("/a/index.html");
        ensure!(self.webroot_answer(&reading(path)) == WebrootAnswer::Malformed, "{path} was not malformed");
        Ok(())
    }

    /// A site of pages has nothing to say to a path it holds nothing at, navigated to or not, nor
    /// to a request that does not read.
    fn a_site_of_pages_answers_only_its_files(&mut self) -> Result<()> {
        self.harness_file("/index.html");
        ensure!(self.webroot_answer(&navigating("/rooms/1")) == WebrootAnswer::Absent, "a missing page was answered");
        ensure!(self.webroot_answer(&reading("/docs")) == WebrootAnswer::Absent, "a missing directory was answered");
        let writing = Asked { reading: false, path: "/index.html", navigates: false };
        ensure!(self.webroot_answer(&writing) == WebrootAnswer::Absent, "a request that does not read was answered");
        Ok(())
    }

    /// A single-page app answers every page a person navigates to that names no file, and `/`,
    /// with its entry point; what a program fetches that names no file, it has nothing to say to.
    fn a_single_page_app_draws_every_page(&mut self) -> Result<()> {
        self.harness_file("/assets/app.js");
        self.harness_file("/index.html");
        self.harness_entry("/index.html");
        let script = self.media_type_of("js");
        for page in ["/", "/rooms/1", "/people/2/", "/assets"] {
            let entry =
                WebrootAnswer::Found { file: self.harness_file("/index.html"), media_type: self.media_type_of("html") };
            ensure!(self.webroot_answer(&navigating(page)) == entry, "{page} was not drawn by the entry point");
        }
        let entry =
            WebrootAnswer::Found { file: self.harness_file("/index.html"), media_type: self.media_type_of("html") };
        ensure!(self.webroot_answer(&reading("/")) == entry, "/ fetched is not the entry point");
        ensure!(
            self.webroot_answer(&reading("/assets/missing.js")) == WebrootAnswer::Absent,
            "a missing file was drawn"
        );
        ensure!(
            matches!(self.webroot_answer(&navigating("/assets/app.js")), WebrootAnswer::Found { media_type, .. } if media_type == script)
        );
        Ok(())
    }

    /// What a site leaves to others it answers nothing at, a file there and a page navigated to
    /// included; a path that only begins with the same letters is the site's.
    fn what_a_site_leaves_it_answers_nothing_at(&mut self) -> Result<()> {
        self.harness_file("/index.html");
        self.harness_file("/api/openapi.json");
        self.harness_file("/apidocs.html");
        self.harness_entry("/index.html");
        self.harness_leave("api");
        for asked in [reading("/api"), reading("/api/openapi.json"), navigating("/api/rooms")] {
            ensure!(self.webroot_answer(&asked) == WebrootAnswer::Absent, "{} was answered", asked.path);
        }
        ensure!(
            matches!(self.webroot_answer(&reading("/apidocs.html")), WebrootAnswer::Found { .. }),
            "/apidocs.html was left"
        );
        Ok(())
    }
}

fn reading(path: &str) -> Asked<'_> {
    Asked { reading: true, path, navigates: false }
}

fn navigating(path: &str) -> Asked<'_> {
    Asked { reading: true, path, navigates: true }
}
