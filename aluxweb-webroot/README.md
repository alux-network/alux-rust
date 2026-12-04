# aluxweb-webroot

`aluxweb-webroot` states what a site built ahead of time answers: a file it holds, served as itself; the page of a directory; and, for a single-page app, its entry point for every page a person navigates to. It does no I/O. An interpreter says what the site holds, and the answer is derived:

```rust ignore
/// Holds a site's files, each at the segments of its path.
pub trait FilesAlg {
    /// A file, as the interpreter reaches it.
    type File;

    /// Returns what the site holds at the segments: never anything outside it.
    fn files_held(&self, segments: &[String]) -> Held<Self::File>;
}

/// Says how a site answers beyond its files.
pub trait WebrootAlg {
    /// Returns the segments of a single-page app's entry point, which answers every page a person
    /// navigates to that names no file, and draws it itself; nothing, for a site of pages.
    fn webroot_entry(&self) -> Option<Vec<String>>;

    /// Tells whether the site leaves the path to whatever it is composed with, such as an API
    /// beside it, answering nothing there.
    fn webroot_leaves(&self, segments: &[String]) -> bool;

    /// Returns the name of the page a directory is answered with, such as `index.html`.
    fn webroot_index(&self) -> &str;
}

/// Names the media type a file is sent as, by the extension of its name.
pub trait MediaTypesAlg {
    /// A media type, as the interpreter sends it.
    type MediaType;

    /// Returns the media type the extension, in lower case, says; arbitrary bytes for one that
    /// says none.
    fn media_type_of(&self, extension: &str) -> Self::MediaType;
}
```

A path's `%XX` escapes are read with `aluxweb_encoding::PercentAlg` ([`WebrootPathsExt::webroot_segments`]).

[`WebrootExt::webroot_answer`] reads an [`Asked`] request and answers:

| Asked | Answer |
| --- | --- |
| A path naming a file | [`WebrootAnswer::Found`], as the media type its extension says ([`MediaTypesAlg`]) |
| A path naming a directory | Its index page ([`WebrootAlg::webroot_index`]) |
| A page a person navigates to, or `/`, naming neither, in a single-page app | The entry point, which draws the page itself |
| A segment beginning with a dot (`..`, `.env`), a backslash, or a nul, however escaped | [`WebrootAnswer::Malformed`] |
| Anything that does not read, a path the site leaves, anything else | [`WebrootAnswer::Absent`] |

`Absent` is the site having nothing to say, so a site composes with whatever stands beside it: a site alone answers it as not found, and a site in front of an API hands the request on. A term written over the algebras holds for every site, wherever its files are:

```rust
use alux_ext::ext;
use aluxweb_encoding::PercentAlg;
use aluxweb_webroot::{Asked, FilesAlg, MediaTypesAlg, WebrootAlg, WebrootAnswer, WebrootExt};

#[ext(name = PreloadExt)]
pub impl<This, File, MediaType> This
where
    This: FilesAlg<File = File> + WebrootAlg + MediaTypesAlg<MediaType = MediaType> + PercentAlg,
{
    /// Returns the files a page fetches, of those named, that the site answers with.
    fn preloaded(&self, named: &[&str]) -> Vec<File> {
        named
            .iter()
            .filter_map(|path| match self.webroot_answer(&Asked { reading: true, path, navigates: false }) {
                WebrootAnswer::Found { file, .. } => Some(file),
                WebrootAnswer::Malformed | WebrootAnswer::Absent => None,
            })
            .collect()
    }
}
```

[`webroot_laws()`] ([`WebrootLaws`]) states each rule above over a site [`WebrootHarnessAlg`] fills, checked by [`alux-laws-check`](https://docs.rs/alux-laws-check) against a site in memory. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.
